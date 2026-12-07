//! The built-in coach: judges the player's moves, picks the computer's reply
//! at the chosen level, and gives friendly advice about the next move.
//!
//! Everything here runs on a background thread (see `run_turn`).

use crate::board::{Color, Kind, Move, Position, Square, square_name};
use crate::engine::{self, Rng, mate_in, value};
use crate::fog::Fog;
use crate::i18n::{Gender, Lang};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

const COACH_DEPTH: i32 = 4;
const COACH_TIME: Duration = Duration::from_millis(600);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    /// Praise for a good move.
    Praise,
    /// Neutral remarks.
    Info,
    /// Mistakes and threats.
    Warning,
    /// Suggestions and challenges.
    Tip,
    /// The computer announcing its own move.
    Computer,
    /// Game results.
    Result,
}

#[derive(Clone, Debug)]
pub struct Comment {
    pub tone: Tone,
    pub text: String,
}

impl Comment {
    pub fn new(tone: Tone, text: impl Into<String>) -> Self {
        Comment { tone, text: text.into() }
    }
}

pub struct TurnRequest {
    pub human: Color,
    pub level: u8,
    pub lang: Lang,
    /// What the player can see: the coach doesn't name hidden pieces.
    pub fog: Fog,
    /// The computer's grammatical gender (follows the voice).
    pub gender: Gender,
    /// The player's move and the position before it, if the player just moved.
    pub human_move: Option<(Position, Move)>,
    /// The current position.
    pub pos: Position,
    /// Hashes of all positions so far, including `pos`.
    pub history: Vec<u64>,
    /// Whether the game is already over (then the computer does not reply).
    pub game_over: bool,
    /// Pieces the player was already warned about last turn (not repeated).
    pub already_warned: Vec<Square>,
    pub seed: u64,
}

/// Facts about the turn that the next turn needs.
#[derive(Clone, Debug, Default)]
pub struct Summary {
    /// How good the player's move was ("excellent" ... "blunder").
    #[cfg_attr(not(test), allow(dead_code))]
    pub quality: Option<&'static str>,
    /// Squares of the player's pieces the coach has warned about.
    pub warned: Vec<Square>,
}

pub struct TurnReply {
    pub reply: Option<Move>,
    pub comments: Vec<Comment>,
    pub summary: Summary,
}

pub fn run_turn(req: TurnRequest, stop: &AtomicBool) -> TurnReply {
    let mut rng = Rng::new(req.seed);
    let mut comments = Vec::new();
    let mut summary = Summary::default();

    if let Some((before, mv)) = req.human_move {
        let history_before = &req.history[..req.history.len().saturating_sub(1)];
        judge_move(&before, mv, history_before, req.lang, req.gender, req.fog, &mut rng, &mut comments, &mut summary, stop);
    }

    let mut reply = None;
    if !req.game_over {
        reply = engine::choose_move(&req.pos, &req.history, req.level, &mut rng, stop);
        if let Some(m) = reply {
            comments.push(Comment::new(Tone::Computer, announce(&req.pos, m, req.lang)));
            let now = req.pos.make_move(m);
            let mut history = req.history.clone();
            history.push(now.hash());
            if !now.legal_moves().is_empty() {
                advise(&now, req.human, &history, &req.already_warned, req.lang, req.gender, &mut rng, &mut comments, &mut summary, stop);
            }
        }
    }
    TurnReply { reply, comments, summary }
}

fn pick<'a>(rng: &mut Rng, options: &[&'a str]) -> &'a str {
    options[rng.below(options.len())]
}

fn captured_piece(pos: &Position, m: Move) -> Option<Kind> {
    match pos.board[m.to] {
        Some(p) => Some(p.kind),
        None if pos.ep == Some(m.to) && pos.board[m.from].is_some_and(|p| p.kind == Kind::Pawn) => Some(Kind::Pawn),
        None => None,
    }
}

fn is_castle(pos: &Position, m: Move) -> bool {
    pos.board[m.from].is_some_and(|p| p.kind == Kind::King) && m.from.abs_diff(m.to) == 2
}

/// Pieces of `color` (other than pawns and the king) that can be won by the
/// opponent: attacked and either undefended or attacked by a cheaper piece.
/// Most valuable first.
pub fn threatened_pieces(pos: &Position, color: Color) -> Vec<(Square, Kind)> {
    let mut out: Vec<(Square, Kind)> = (0..64)
        .filter_map(|s| pos.board[s].filter(|p| p.color == color).map(|p| (s, p.kind)))
        .filter(|&(_, k)| k != Kind::Pawn && k != Kind::King)
        .filter(|&(s, _)| can_be_won(pos, s))
        .collect();
    out.sort_by_key(|&(_, k)| -value(k));
    out
}

/// How a piece came to be lost (see `Reason::Hangs`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hang {
    /// The piece that just moved can be taken.
    Moved,
    /// The piece was already under attack and was left there.
    Left,
    /// The move took away the piece's protection.
    Exposed,
}

/// Why the player's move was worse than the best one, in terms a beginner
/// can follow. Squares and moves are from the position after the move.
/// The computer's pieces are `None` when hidden from the player (blind mode).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Reason {
    /// Now the computer can checkmate in this many moves.
    AllowsMate(i32),
    /// The computer can win the piece `kind` on `sq` with its `attacker`.
    Hangs { kind: Kind, sq: Square, attacker: Option<Kind>, how: Hang, defended: bool },
    /// The computer's reply (its piece and move) hits two pieces at once.
    Fork { by: Option<(Kind, String)>, targets: [Kind; 2] },
    /// The best move would have taken the computer's `kind` on `sq`.
    MissedCapture { kind: Option<Kind>, sq: Square },
    /// No simple story: name the computer's strong reply.
    Threat { reply: Option<String> },
}

/// Finds out why `mv` was worse than `best_mv`, by looking at the
/// computer's best reply and at what the best move would have done.
fn explain(
    before: &Position,
    mv: Move,
    after: &Position,
    best_mv: Move,
    history: &[u64],
    fog: Fog,
    stop: &AtomicBool,
) -> Option<Reason> {
    let me = before.side;
    let (seen_before, seen_after) = (fog.sees(before, me), fog.sees(after, me));
    let visible = |s: Square| seen_after[s];
    let mut hist = history.to_vec();
    hist.push(after.hash());
    let replies = engine::analyze(after, &hist, COACH_DEPTH - 1, COACH_TIME / 2, stop);
    let first = replies.first().copied();
    if let Some((reply, score)) = first {
        if let Some(n) = mate_in(score).filter(|&n| n > 0) {
            return Some(Reason::AllowsMate(n));
        }
        if let (Some(victim), Some(attacker)) = (after.board[reply.to].map(|p| p.kind), after.board[reply.from].map(|p| p.kind)) {
            let sq = reply.to;
            let defended = after.is_attacked(sq, me);
            if !defended || value(attacker) < value(victim) {
                let how = if sq == mv.to {
                    Hang::Moved
                } else if before.board[sq].is_some_and(|p| p.color == me) && can_be_won(before, sq) {
                    Hang::Left
                } else {
                    Hang::Exposed
                };
                let attacker = Some(attacker).filter(|_| visible(reply.from));
                return Some(Reason::Hangs { kind: victim, sq, attacker, how, defended });
            }
        }
        if let Some((attacker, targets)) = find_fork(after, reply, me) {
            let by = Some((attacker, after.san(reply))).filter(|_| visible(reply.from));
            return Some(Reason::Fork { by, targets });
        }
    }
    if let Some(kind) = captured_piece(before, best_mv)
        && captured_piece(before, mv).is_none_or(|k| value(k) < value(kind))
    {
        let kind = Some(kind).filter(|_| seen_before[best_mv.to]);
        return Some(Reason::MissedCapture { kind, sq: best_mv.to });
    }
    first.map(|(reply, _)| Reason::Threat { reply: Some(after.san(reply)).filter(|_| visible(reply.from)) })
}

/// Whether `reply` attacks two or more of `me`'s pieces (other than pawns)
/// that it could win: the king, or pieces worth more or left unprotected.
fn find_fork(after: &Position, reply: Move, me: Color) -> Option<(Kind, [Kind; 2])> {
    let attacker = after.board[reply.from]?.kind;
    let pos = after.make_move(reply);
    let worth = |k: Kind| if k == Kind::King { 10_000 } else { value(k) };
    let mut targets: Vec<Kind> = (0..64)
        .filter_map(|s| pos.board[s].filter(|p| p.color == me && p.kind != Kind::Pawn).map(|p| (s, p.kind)))
        .filter(|&(s, k)| pos.attackers(s, me.opp()).contains(&reply.to) && (worth(k) > value(attacker) || !pos.is_attacked(s, me)))
        .map(|(_, k)| k)
        .collect();
    if targets.len() < 2 {
        return None;
    }
    targets.sort_by_key(|&k| -worth(k));
    Some((attacker, [targets[0], targets[1]]))
}

/// Whether the opponent of the piece on `s` can win it: it is attacked and
/// either unprotected or attacked by a cheaper piece.
fn can_be_won(pos: &Position, s: Square) -> bool {
    let Some(piece) = pos.board[s] else { return false };
    let cheapest = pos.attackers(s, piece.color.opp()).iter().filter_map(|&a| pos.board[a].map(|p| value(p.kind))).min();
    cheapest.is_some_and(|c| c < value(piece.kind) || !pos.is_attacked(s, piece.color))
}

fn judge_move(
    before: &Position,
    mv: Move,
    history: &[u64],
    lang: Lang,
    me: Gender,
    fog: Fog,
    rng: &mut Rng,
    out: &mut Vec<Comment>,
    summary: &mut Summary,
    stop: &AtomicBool,
) {
    let scored = engine::analyze(before, history, COACH_DEPTH, COACH_TIME, stop);
    let Some(&(best_mv, best)) = scored.first() else { return };
    let played = scored.iter().find(|(m, _)| *m == mv).map_or(best, |x| x.1);
    let second = scored.get(1).map_or(best, |x| x.1);
    let loss = (best - played).max(0);
    let best_san = lang.san(&before.san(best_mv));
    let after = before.make_move(mv);

    let quality = if mv == best_mv || loss <= 15 {
        if scored.len() > 1 && best - second >= 150 { "excellent" } else { "good" }
    } else if played >= 400 && mate_in(best).is_none() {
        // Still clearly winning: don't nitpick.
        "good"
    } else if loss <= 60 {
        "ok"
    } else if loss <= 150 {
        "inaccuracy"
    } else if loss <= 300 {
        "mistake"
    } else {
        "blunder"
    };
    summary.quality = Some(quality);

    let missed_mate = mate_in(best).is_some_and(|n| n > 0) && mate_in(played).is_none_or(|n| n <= 0);
    if missed_mate {
        out.push(Comment::new(Tone::Warning, lang.missed_mate(&best_san)));
        return;
    }

    let text = match quality {
        "excellent" => pick(rng, lang.excellent(me)).to_owned(),
        "good" => {
            if is_castle(before, mv) {
                lang.castled().to_owned()
            } else if let Some(k) = captured_piece(before, mv).filter(|&k| k != Kind::Pawn) {
                lang.won_piece(k)
            } else if mv.promo.is_some() {
                lang.promoted().to_owned()
            } else if rng.next_f64() < 0.5 {
                pick(rng, lang.good()).to_owned()
            } else {
                return;
            }
        }
        "ok" => {
            if rng.next_f64() < 0.5 {
                lang.ok_move(&best_san)
            } else {
                return;
            }
        }
        _ => {
            let reason = explain(before, mv, &after, best_mv, history, fog, stop)
                // Naming my reply explains little for a small slip.
                .filter(|r| quality != "inaccuracy" || !matches!(r, Reason::Threat { .. }));
            if let Some(Reason::Hangs { sq, .. }) = reason {
                summary.warned.push(sq);
            }
            let why = match &reason {
                Some(r) => format!("{} {}", lang.reason(r), lang.better_was(&best_san)),
                None if quality == "inaccuracy" => lang.slightly_better(&best_san),
                None => lang.better_was(&best_san),
            };
            match quality {
                "inaccuracy" => why,
                "mistake" => format!("{} {why} {}", pick(rng, lang.mistake()), lang.try_undo()),
                _ => format!("{} {why} {}", pick(rng, lang.blunder()), lang.try_undo()),
            }
        }
    };
    let tone = match quality {
        "excellent" | "good" => Tone::Praise,
        "ok" | "inaccuracy" => Tone::Info,
        _ => Tone::Warning,
    };
    out.push(Comment::new(tone, text));
}

fn announce(pos: &Position, m: Move, lang: Lang) -> String {
    let san = lang.san(&pos.san(m));
    if is_castle(pos, m) {
        return lang.i_castle(&san);
    }
    if let Some(k) = captured_piece(pos, m) {
        return lang.i_take(k, &square_name(m.to), &san);
    }
    if san.ends_with('+') {
        return lang.i_check(&san);
    }
    lang.i_play(&san)
}

fn advise(
    pos: &Position,
    human: Color,
    history: &[u64],
    already_warned: &[Square],
    lang: Lang,
    me: Gender,
    rng: &mut Rng,
    out: &mut Vec<Comment>,
    summary: &mut Summary,
    stop: &AtomicBool,
) {
    let scored = engine::analyze(pos, history, COACH_DEPTH, COACH_TIME, stop);
    let Some(&(best_mv, best)) = scored.first() else { return };
    let second = scored.get(1).map_or(best, |x| x.1);
    let threatened = threatened_pieces(pos, human);

    let mut said = false;
    if pos.in_check(human) {
        out.push(Comment::new(Tone::Warning, lang.in_check()));
        said = true;
    } else if let Some(&(s, k)) = threatened.first() {
        // Don't nag about the same piece turn after turn.
        let nagged = already_warned.contains(&s) || summary.warned.contains(&s);
        summary.warned.push(s);
        if !nagged {
            out.push(Comment::new(Tone::Warning, lang.under_attack(k, &square_name(s))));
            said = true;
        }
    }

    if let Some(n) = mate_in(best).filter(|&n| n > 0) {
        out.push(Comment::new(Tone::Tip, lang.mate_in(n)));
        return;
    }
    if scored.len() > 1 && best - second >= 150 && best > -200 {
        let text = if captured_piece(pos, best_mv).is_some() {
            lang.can_win_something(me)
        } else {
            lang.strong_move_exists()
        };
        out.push(Comment::new(Tone::Tip, text));
        return;
    }
    if !said && rng.next_f64() < 0.35
        && let Some(tip) = opening_tip(pos, human, lang)
    {
        out.push(Comment::new(Tone::Tip, tip));
    }
}

fn opening_tip(pos: &Position, human: Color, lang: Lang) -> Option<&'static str> {
    if pos.fullmove > 12 {
        return None;
    }
    let home = if human == Color::White { 0 } else { 56 };
    let at_home = |s: Square, kind: Kind| pos.board[home + s].is_some_and(|p| p.color == human && p.kind == kind);
    let undeveloped = [(1, Kind::Knight), (6, Kind::Knight), (2, Kind::Bishop), (5, Kind::Bishop)]
        .iter()
        .filter(|&&(s, k)| at_home(s, k))
        .count();
    let can_castle = pos.castling & if human == Color::White { 0b0011 } else { 0b1100 } != 0;

    if pos.fullmove >= 7 && at_home(4, Kind::King) && can_castle {
        Some(lang.tip_castle())
    } else if pos.fullmove >= 4 && undeveloped >= 3 {
        Some(lang.tip_develop())
    } else if pos.fullmove <= 3 {
        Some(lang.tip_center())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::parse_square;

    fn mv(from: &str, to: &str) -> Move {
        Move::new(parse_square(from).unwrap(), parse_square(to).unwrap())
    }

    #[test]
    fn flags_hanging_queen_blunder() {
        // 1. e4 e5 2. Qh5 Nc6, then White plays Qxe5+?? which loses the queen to Nxe5.
        let before = Position::from_fen("r1bqkbnr/pppp1ppp/2n5/4p2Q/4P3/8/PPPP1PPP/RNB1KBNR w KQkq - 2 3").unwrap();
        let m = mv("h5", "e5");
        let after = before.make_move(m);
        let req = TurnRequest {
            human: Color::White,
            level: 5,
            lang: Lang::En,
            fog: Fog::Off,
            gender: Gender::Female,
            human_move: Some((before, m)),
            pos: after,
            history: vec![before.hash(), after.hash()],
            game_over: false,
            already_warned: vec![],
            seed: 7,
        };
        let r = run_turn(req, &AtomicBool::new(false));
        assert_eq!(r.summary.quality, Some("blunder"));
        assert!(r.reply.is_some());
    }

    #[test]
    fn spots_threatened_piece() {
        // White knight on c3 attacked by a black pawn on b4.
        let pos = Position::from_fen("4k3/8/8/8/1p6/2N5/8/4K3 w - - 0 1").unwrap();
        assert_eq!(threatened_pieces(&pos, Color::White), vec![(parse_square("c3").unwrap(), Kind::Knight)]);
    }

    #[test]
    fn every_level_returns_a_legal_move() {
        let pos = Position::start();
        let legal = pos.legal_moves();
        for level in 1..=9 {
            let m = engine::choose_move(&pos, &[pos.hash()], level, &mut Rng::new(level as u64), &AtomicBool::new(false));
            assert!(legal.contains(&m.unwrap()), "level {level}");
        }
    }
}

#[cfg(test)]
mod ladder {
    use super::*;
    use crate::game::{Game, Outcome};
    use std::time::Instant;

    /// Level-vs-level matches with timing: `cargo test --release ladder -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn level_ladder() {
        let mut rng = Rng::new(42);
        for (weak, strong) in [(1, 3), (3, 5), (5, 7), (7, 9), (9, 10)] {
            let (mut score, mut max_ms) = (0.0, 0u128);
            for g in 0..6 {
                let strong_color = if g % 2 == 0 { Color::White } else { Color::Black };
                let mut game = Game::new();
                while game.outcome().is_none() && game.moves.len() < 160 {
                    let level = if game.pos.side == strong_color { strong } else { weak };
                    let t = Instant::now();
                    let m = engine::choose_move(&game.pos, game.hashes(), level, &mut rng, &AtomicBool::new(false)).unwrap();
                    max_ms = max_ms.max(t.elapsed().as_millis());
                    game.play(m);
                }
                score += match game.outcome() {
                    Some(Outcome::Checkmate { winner }) if winner == strong_color => 1.0,
                    Some(Outcome::Checkmate { .. }) => 0.0,
                    _ => 0.5,
                };
            }
            println!("level {strong} vs level {weak}: {score}/6 for the stronger level, slowest move {max_ms} ms");
        }
    }
}

#[cfg(test)]
mod demo {
    use super::*;
    use crate::game::Game;

    /// Prints the coach's commentary for a weak simulated player:
    /// `cargo test --release commentary_demo -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn commentary_demo() {
        let mut rng = Rng::new(3);
        let mut game = Game::new();
        let mut warned = Vec::new();
        while game.outcome().is_none() && game.moves.len() < 40 {
            let before = game.pos;
            let m = engine::choose_move(&before, game.hashes(), 2, &mut rng, &AtomicBool::new(false)).unwrap();
            println!("Player: {}", before.san(m));
            game.play(m);
            let req = TurnRequest {
                human: Color::White,
                level: 3,
                lang: Lang::Ru,
                fog: Fog::Off,
                gender: Gender::Female,
                human_move: Some((before, m)),
                pos: game.pos,
                history: game.hashes().to_vec(),
                game_over: game.outcome().is_some(),
                already_warned: warned.clone(),
                seed: rng.next_u64(),
            };
            let r = run_turn(req, &AtomicBool::new(false));
            warned = r.summary.warned.clone();
            for c in r.comments {
                println!("    [{:?}] {}", c.tone, c.text);
            }
            match r.reply {
                Some(reply) => game.play(reply),
                None => break,
            }
        }
    }
}
