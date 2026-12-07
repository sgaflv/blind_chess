//! The built-in coach: judges the player's moves, picks the computer's reply
//! at the chosen level, and gives friendly advice about the next move.
//!
//! Everything here runs on a background thread (see `run_turn`).

use crate::board::{Color, Kind, Move, Position, Square, square_name};
use crate::engine::{self, Rng, mate_in, value};
use crate::fog::Fog;
use crate::i18n::{Gender, Lang};
use crate::phrases::Picker;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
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
    /// The advice given about the player's last move (not repeated).
    pub last_idea: Option<Idea>,
    /// What the computer's last move captured: the square and the piece.
    pub last_capture: Option<(Square, Kind)>,
    pub seed: u64,
    /// Chooses phrasings; shared with the app, so it remembers what was
    /// said in earlier turns.
    pub phrases: Arc<Mutex<Picker>>,
}

/// Facts about the turn that the next turn needs.
#[derive(Clone, Debug, Default)]
pub struct Summary {
    /// How good the player's move was ("excellent" ... "blunder").
    #[cfg_attr(not(test), allow(dead_code))]
    pub quality: Option<&'static str>,
    /// Squares of the player's pieces the coach has warned about.
    pub warned: Vec<Square>,
    /// The advice given about the player's move, if any.
    pub idea: Option<Idea>,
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

    // Judge the player's move first, but word the verdict only once the
    // computer's reply is known: an explanation like "your rook hangs"
    // then says either "and I take it" or "I could have taken it".
    let verdict = req.human_move.map(|(before, mv)| {
        let history_before = &req.history[..req.history.len().saturating_sub(1)];
        judge_move(&before, mv, history_before, &req, &mut rng, stop)
    });

    let reply = if req.game_over { None } else { engine::choose_move(&req.pos, &req.history, req.level, &mut rng, stop) };
    let mut phrases = req.phrases.lock().unwrap_or_else(|e| e.into_inner());

    if let Some(v) = verdict {
        summary.quality = Some(v.quality);
        let realized = v.reason.as_ref().is_some_and(|r| realized(r, reply, &req.pos, &req.history, stop));
        if let Some(Explained { reason: Reason::Hangs { sq, .. }, .. }) = &v.reason
            && !realized
        {
            summary.warned.push(*sq);
        }
        if let Some(c) = word_verdict(&v, realized, req.lang, req.gender, &mut phrases) {
            comments.push(c);
            summary.idea = v.idea.filter(|_| v.reason.is_none());
        }
    }

    if let Some(m) = reply {
        comments.push(Comment::new(Tone::Computer, announce(&req.pos, m, req.lang, &mut phrases)));
        let now = req.pos.make_move(m);
        let mut history = req.history.clone();
        history.push(now.hash());
        if !now.legal_moves().is_empty() {
            advise(&now, req.human, &history, &req.already_warned, req.lang, req.gender, &mut rng, &mut phrases, &mut comments, &mut summary, stop);
        }
    }
    TurnReply { reply, comments, summary }
}

pub fn captured_piece(pos: &Position, m: Move) -> Option<Kind> {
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

/// A reason, with the computer's reply it is about (if any), so the coach
/// can tell whether the computer actually plays it.
#[derive(Clone, Debug)]
struct Explained {
    reason: Reason,
    key: Option<Move>,
}

/// What the better move would have done (said after "X was a bit better:").
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Idea {
    Check,
    Castle,
    /// Saves the player's attacked `kind` on `sq`.
    Saves { kind: Kind, sq: Square },
    /// Attacks the computer's `kind` on `sq`.
    Attacks { kind: Kind, sq: Square },
    /// Brings a knight or bishop out in the opening.
    Develops(Kind),
    /// Occupies the center in the opening.
    Center,
    Promotes,
}

/// What is wrong with the played move itself, by opening rules of thumb.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Concern {
    EarlyQueen,
    KingWalk,
    RookPawn,
}

/// What a capture by the player amounts to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Capture {
    /// Took `got` and nothing can be taken back.
    Won(Kind),
    /// Took `got` back after the computer captured on the same square.
    TookBack(Kind),
    /// Gave `gave` for `got`, of about the same value.
    Exchange { gave: Kind, got: Kind },
    /// Gave the cheaper `gave` for `got`.
    GoodTrade { gave: Kind, got: Kind },
}

/// What the player's capture `mv` amounts to, given what the computer took
/// on its last move (`last_capture`: square and piece). None when it is not
/// a capture worth remarking on (pawns, or giving more than taking).
fn classify_capture(before: &Position, mv: Move, last_capture: Option<(Square, Kind)>) -> Option<Capture> {
    let got = captured_piece(before, mv)?;
    let gave = before.board[mv.from]?.kind;
    let after = before.make_move(mv);
    let can_take_back = after.legal_moves().iter().any(|m| m.to == mv.to);
    if let Some((sq, lost)) = last_capture
        && sq == mv.to
        && value(got) - value(lost) <= 50
    {
        // Even again only if about as much came back as was lost.
        let even = value(lost) - value(got) <= 50;
        return (even && got != Kind::Pawn).then_some(Capture::TookBack(got));
    }
    if got == Kind::Pawn {
        return None;
    }
    if !can_take_back {
        return Some(Capture::Won(got));
    }
    let gain = value(got) - value(gave);
    if gain.abs() <= 50 {
        Some(Capture::Exchange { gave, got })
    } else if gain > 0 {
        Some(Capture::GoodTrade { gave, got })
    } else {
        None
    }
}

/// The coach's verdict on the player's move, before it is put into words.
struct Verdict {
    quality: &'static str,
    best_san: String,
    /// Mistakes and blunders: why the move was bad.
    reason: Option<Explained>,
    /// Small slips: why the better move was better.
    idea: Option<Idea>,
    concern: Option<Concern>,
    missed_mate: bool,
    /// Something to praise (or explain) in a good move.
    castled: bool,
    capture: Option<Capture>,
    promoted: bool,
    /// Whether a plain move is worth a remark at all (decided at random).
    chatty: bool,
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
) -> Option<Explained> {
    let me = before.side;
    let (seen_before, seen_after) = (fog.sees(before, me), fog.sees(after, me));
    let visible = |s: Square| seen_after[s];
    let mut hist = history.to_vec();
    hist.push(after.hash());
    let replies = engine::analyze(after, &hist, COACH_DEPTH - 1, COACH_TIME / 2, stop);
    let first = replies.first().copied();
    if let Some((reply, score)) = first {
        let key = Some(reply);
        if let Some(n) = mate_in(score).filter(|&n| n > 0) {
            return Some(Explained { reason: Reason::AllowsMate(n), key });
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
                let attacker = visible(reply.from).then_some(attacker);
                return Some(Explained { reason: Reason::Hangs { kind: victim, sq, attacker, how, defended }, key });
            }
        }
        if let Some((attacker, targets)) = find_fork(after, reply, me) {
            let by = visible(reply.from).then(|| (attacker, after.san(reply)));
            return Some(Explained { reason: Reason::Fork { by, targets }, key });
        }
    }
    if let Some(kind) = captured_piece(before, best_mv)
        && captured_piece(before, mv).is_none_or(|k| value(k) < value(kind))
    {
        let kind = seen_before[best_mv.to].then_some(kind);
        return Some(Explained { reason: Reason::MissedCapture { kind, sq: best_mv.to }, key: None });
    }
    first.map(|(reply, _)| Explained {
        reason: Reason::Threat { reply: visible(reply.from).then(|| after.san(reply)) },
        key: Some(reply),
    })
}

/// Whether the computer's actual `reply` does what the reason warned about.
fn realized(e: &Explained, reply: Option<Move>, pos: &Position, history: &[u64], stop: &AtomicBool) -> bool {
    let Some(reply) = reply else { return false };
    match &e.reason {
        // Any capture of the piece counts, whichever piece takes it.
        Reason::Hangs { sq, .. } => reply.to == *sq,
        Reason::MissedCapture { .. } => false,
        // Another mating move counts too.
        Reason::AllowsMate(_) => {
            e.key == Some(reply) || {
                let now = pos.make_move(reply);
                let mut hist = history.to_vec();
                hist.push(now.hash());
                let scored = engine::analyze(&now, &hist, COACH_DEPTH - 1, COACH_TIME / 2, stop);
                scored.first().is_some_and(|&(_, score)| mate_in(score).is_some_and(|n| n < 0))
            }
        }
        _ => e.key == Some(reply),
    }
}

const CENTER: [Square; 4] = [27, 28, 35, 36];

/// What the better move `best` does that the played `mv` doesn't.
fn find_idea(before: &Position, mv: Move, best: Move, fog: Fog) -> Option<Idea> {
    let me = before.side;
    let played_after = before.make_move(mv);
    let best_after = before.make_move(best);
    if best.promo.is_some() && mv.promo.is_none() {
        return Some(Idea::Promotes);
    }
    if is_castle(before, best) && !is_castle(before, mv) {
        return Some(Idea::Castle);
    }
    // A piece under attack that the best move saves and the played one doesn't.
    for (sq, kind) in threatened_pieces(before, me) {
        let now_at = |m: Move| if m.from == sq { m.to } else { sq };
        let safe_after_best = !can_be_won(&best_after, now_at(best));
        let lost_after_played = can_be_won(&played_after, now_at(mv));
        if safe_after_best && lost_after_played {
            return Some(Idea::Saves { kind, sq });
        }
    }
    if before.san(best).ends_with('+') && !before.san(mv).ends_with('+') {
        return Some(Idea::Check);
    }
    // A piece of the computer's that the best move attacks and the player can see.
    let seen = fog.sees(before, me);
    let attacked_before = threatened_pieces(before, me.opp());
    let attacked_played = threatened_pieces(&played_after, me.opp());
    if let Some(&(sq, kind)) = threatened_pieces(&best_after, me.opp())
        .iter()
        .find(|(s, _)| seen[*s] && !attacked_before.iter().any(|a| a.0 == *s) && !attacked_played.iter().any(|a| a.0 == *s))
    {
        return Some(Idea::Attacks { kind, sq });
    }
    if before.fullmove <= 10 {
        let home_rank = if me == Color::White { 0 } else { 7 };
        let develops = |m: Move| {
            before.board[m.from].filter(|p| matches!(p.kind, Kind::Knight | Kind::Bishop) && m.from / 8 == home_rank).map(|p| p.kind)
        };
        if let Some(kind) = develops(best)
            && develops(mv).is_none()
        {
            return Some(Idea::Develops(kind));
        }
        if CENTER.contains(&best.to) && !CENTER.contains(&mv.to) {
            return Some(Idea::Center);
        }
    }
    None
}

/// Opening rules of thumb the played move breaks (and the best move doesn't).
fn find_concern(before: &Position, mv: Move, best: Move) -> Option<Concern> {
    if before.fullmove > 10 || captured_piece(before, mv).is_some() {
        return None;
    }
    let kind = |m: Move| before.board[m.from].map(|p| p.kind);
    if kind(mv) == Some(Kind::Queen) && kind(best) != Some(Kind::Queen) && before.fullmove <= 6 {
        return Some(Concern::EarlyQueen);
    }
    if kind(mv) == Some(Kind::King) && !is_castle(before, mv) && kind(best) != Some(Kind::King) && !before.in_check(before.side) {
        return Some(Concern::KingWalk);
    }
    let edge = |m: Move| kind(m) == Some(Kind::Pawn) && matches!(m.from % 8, 0 | 7);
    if edge(mv) && !edge(best) && before.fullmove <= 8 {
        return Some(Concern::RookPawn);
    }
    None
}

/// Whether `reply` attacks two or more of `me`'s pieces (other than pawns)
/// that it could win: the king, or pieces worth more or left unprotected.
fn find_fork(after: &Position, reply: Move, me: Color) -> Option<(Kind, [Kind; 2])> {
    let attacker = after.board[reply.from]?.kind;
    let pos = after.make_move(reply);
    let worth = |k: Kind| if k == Kind::King { 10_000 } else { value(k) };
    let mut targets: Vec<Kind> = (0..64)
        .filter_map(|s| pos.board[s].filter(|p| p.color == me && p.kind != Kind::Pawn).map(|p| (s, p.kind)))
        .filter(|&(s, k)| pos.attackers(s, me.opp()).contains(&reply.to) && (worth(k) > worth(attacker) || !pos.is_attacked(s, me)))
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
    let attackers: Vec<Kind> = pos.attackers(s, piece.color.opp()).iter().filter_map(|&a| pos.board[a].map(|p| p.kind)).collect();
    if !pos.is_attacked(s, piece.color) {
        return !attackers.is_empty();
    }
    // A protected piece is only lost to a cheaper attacker; the king can't
    // take a protected piece at all.
    attackers.iter().any(|&k| k != Kind::King && value(k) < value(piece.kind))
}

fn judge_move(
    before: &Position,
    mv: Move,
    history: &[u64],
    req: &TurnRequest,
    rng: &mut Rng,
    stop: &AtomicBool,
) -> Verdict {
    let TurnRequest { fog, ref already_warned, last_idea, last_capture, .. } = *req;
    let scored = engine::analyze(before, history, COACH_DEPTH, COACH_TIME, stop);
    let mut v = Verdict {
        quality: "good",
        best_san: String::new(),
        reason: None,
        idea: None,
        concern: None,
        missed_mate: false,
        castled: false,
        capture: None,
        promoted: false,
        chatty: false,
    };
    let Some(&(best_mv, best)) = scored.first() else { return v };
    let played = scored.iter().find(|(m, _)| *m == mv).map_or(best, |x| x.1);
    let second = scored.get(1).map_or(best, |x| x.1);
    let loss = (best - played).max(0);
    v.best_san = before.san(best_mv);
    v.quality = if mv == best_mv || loss <= 15 {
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
    v.missed_mate = mate_in(best).is_some_and(|n| n > 0) && mate_in(played).is_none_or(|n| n <= 0);
    match v.quality {
        "excellent" => {}
        "good" => {
            v.castled = is_castle(before, mv);
            v.capture = classify_capture(before, mv, last_capture);
            v.promoted = mv.promo.is_some();
            v.chatty = rng.next_f64() < 0.5;
        }
        "ok" | "inaccuracy" => {
            // The same advice as last turn would sound like nagging.
            v.idea = find_idea(before, mv, best_mv, fog).filter(|&i| Some(i) != last_idea);
            v.concern = find_concern(before, mv, best_mv);
            if v.quality == "inaccuracy" {
                // A concrete tactical reason beats a general one, but naming
                // the computer's strong reply says little for a small slip.
                let after = before.make_move(mv);
                // Nor is a piece the coach already went on about last turn.
                v.reason = explain(before, mv, &after, best_mv, history, fog, stop).filter(|e| match e.reason {
                    Reason::Threat { .. } => false,
                    Reason::Hangs { sq, how: Hang::Left, .. } => !already_warned.contains(&sq),
                    _ => true,
                });
            }
            let explained = v.idea.is_some() || v.concern.is_some() || v.reason.is_some();
            v.chatty = v.quality == "inaccuracy" || rng.next_f64() < if explained { 0.7 } else { 0.3 };
        }
        _ => {
            let after = before.make_move(mv);
            v.reason = explain(before, mv, &after, best_mv, history, fog, stop);
        }
    }
    v
}

/// Puts the verdict into words, now that the computer's reply is known.
fn word_verdict(v: &Verdict, realized: bool, lang: Lang, me: Gender, p: &mut Picker) -> Option<Comment> {
    let best = lang.san(&v.best_san);
    if v.missed_mate {
        return Some(Comment::new(Tone::Warning, p.pick("missed_mate", lang.missed_mate(&best))));
    }
    let reason = |p: &mut Picker| v.reason.as_ref().map(|e| p.pick("reason", lang.reason(&e.reason, realized, me)));
    let text = match v.quality {
        "excellent" => p.pick("excellent", lang.excellent(me)),
        "good" if v.castled => p.pick("castled", lang.castled()),
        "good" if v.capture.is_some() => match v.capture.unwrap() {
            Capture::Won(k) => p.pick("won_piece", lang.won_piece(k)),
            Capture::TookBack(k) => p.pick("took_back", lang.took_back(k)),
            Capture::Exchange { gave, got } => p.pick("exchange", lang.exchange(gave, got)),
            Capture::GoodTrade { gave, got } => p.pick("good_trade", lang.good_trade(gave, got)),
        },
        "good" if v.promoted => p.pick("promoted", lang.promoted()),
        "good" if v.chatty => p.pick("good", lang.good()),
        "good" => return None,
        "ok" | "inaccuracy" if !v.chatty => return None,
        "ok" | "inaccuracy" => {
            let lead = if v.quality == "ok" {
                p.pick("ok_lead", lang.ok_lead())
            } else {
                p.pick("inaccuracy_lead", lang.inaccuracy_lead())
            };
            if let Some(why) = reason(p) {
                format!("{lead} {why} {}", p.pick("better_was", lang.better_was(&best)))
            } else {
                let better = cap_first(&p.pick("slightly_better", lang.slightly_better(&best, me)));
                match (v.idea, v.concern) {
                    (Some(idea), _) => format!("{lead} {better}: {}.", p.pick("idea", lang.idea(&idea))),
                    (None, Some(c)) => format!("{lead} {} {better}.", p.pick("concern", lang.concern(c))),
                    (None, None) => format!("{lead} {better}."),
                }
            }
        }
        quality => {
            let lead = if quality == "mistake" { p.pick("mistake", lang.mistake()) } else { p.pick("blunder", lang.blunder()) };
            let why = reason(p).map(|w| format!(" {w}")).unwrap_or_default();
            format!("{lead}{why} {} {}", p.pick("better_was", lang.better_was(&best)), p.pick("try_undo", lang.try_undo()))
        }
    };
    let tone = match v.quality {
        "good" if matches!(v.capture, Some(Capture::Exchange { .. })) => Tone::Info,
        "excellent" | "good" => Tone::Praise,
        "ok" | "inaccuracy" => Tone::Info,
        _ => Tone::Warning,
    };
    Some(Comment::new(tone, text))
}

fn cap_first(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

fn announce(pos: &Position, m: Move, lang: Lang, p: &mut Picker) -> String {
    let san = lang.san(&pos.san(m));
    if is_castle(pos, m) {
        return p.pick("i_castle", lang.i_castle(&san));
    }
    if let Some(k) = captured_piece(pos, m) {
        return p.pick("i_take", lang.i_take(k, &square_name(m.to), &san));
    }
    if san.ends_with('+') {
        return p.pick("i_check", lang.i_check(&san));
    }
    p.pick("i_play", lang.i_play(&san))
}

#[allow(clippy::too_many_arguments)]
fn advise(
    pos: &Position,
    human: Color,
    history: &[u64],
    already_warned: &[Square],
    lang: Lang,
    me: Gender,
    rng: &mut Rng,
    p: &mut Picker,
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
        out.push(Comment::new(Tone::Warning, p.pick("in_check", lang.in_check())));
        said = true;
    } else if let Some(&(s, k)) = threatened.first() {
        // Don't nag about the same piece turn after turn.
        let nagged = already_warned.contains(&s) || summary.warned.contains(&s);
        summary.warned.push(s);
        if !nagged {
            out.push(Comment::new(Tone::Warning, p.pick("under_attack", lang.under_attack(k, &square_name(s)))));
            said = true;
        }
    }
    if let Some(n) = mate_in(best).filter(|&n| n > 0) {
        out.push(Comment::new(Tone::Tip, p.pick("mate_in", lang.mate_in(n))));
        return;
    }
    if scored.len() > 1 && best - second >= 150 && best > -200 {
        let text = if captured_piece(pos, best_mv).is_some() {
            p.pick("can_win_something", lang.can_win_something(me))
        } else {
            p.pick("strong_move_exists", lang.strong_move_exists())
        };
        out.push(Comment::new(Tone::Tip, text));
        return;
    }
    if !said
        && rng.next_f64() < 0.35
        && let Some((key, tips)) = opening_tip(pos, human, lang)
    {
        out.push(Comment::new(Tone::Tip, p.pick(key, tips)));
    }
}

fn opening_tip(pos: &Position, human: Color, lang: Lang) -> Option<(&'static str, Vec<String>)> {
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
        Some(("tip_castle", lang.tip_castle()))
    } else if pos.fullmove >= 4 && undeveloped >= 3 {
        Some(("tip_develop", lang.tip_develop()))
    } else if pos.fullmove <= 3 {
        Some(("tip_center", lang.tip_center()))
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
            last_idea: None,
            last_capture: None,
            seed: 7,
            phrases: Arc::new(Mutex::new(Picker::new(7))),
        };
        let r = run_turn(req, &AtomicBool::new(false));
        assert_eq!(r.summary.quality, Some("blunder"));
        assert!(r.reply.is_some());
    }

    #[test]
    fn trading_queens_is_an_exchange_not_a_win() {
        // White's queen takes the black queen on d8; the black king takes back.
        let pos = Position::from_fen("3qk3/8/8/8/8/8/8/3QK3 w - - 0 1").unwrap();
        let capture = classify_capture(&pos, mv("d1", "d8"), None);
        assert_eq!(capture, Some(Capture::Exchange { gave: Kind::Queen, got: Kind::Queen }));
        // An unprotected queen is simply won.
        let pos = Position::from_fen("4k3/8/8/3q4/8/8/8/3QK3 w - - 0 1").unwrap();
        assert_eq!(classify_capture(&pos, mv("d1", "d5"), None), Some(Capture::Won(Kind::Queen)));
        // A pawn for a protected knight is a good trade.
        let pos = Position::from_fen("4k3/2p5/3n4/4P3/8/8/8/4K3 w - - 0 1").unwrap();
        assert_eq!(classify_capture(&pos, mv("e5", "d6"), None), Some(Capture::GoodTrade { gave: Kind::Pawn, got: Kind::Knight }));
        // The black knight just took White's knight on d4; the pawn takes back.
        let pos = Position::from_fen("4k3/8/8/8/3n4/2P5/8/4K3 w - - 0 1").unwrap();
        let d4 = parse_square("d4").unwrap();
        assert_eq!(classify_capture(&pos, mv("c3", "d4"), Some((d4, Kind::Knight))), Some(Capture::TookBack(Kind::Knight)));
        // Taking back only a pawn for a lost knight isn't "even again".
        let pos = Position::from_fen("4k3/8/8/8/3p4/2P5/8/4K3 w - - 0 1").unwrap();
        assert_eq!(classify_capture(&pos, mv("c3", "d4"), Some((d4, Kind::Knight))), None);
    }

    #[test]
    fn protected_piece_is_safe_from_king_and_bigger_pieces() {
        // White bishop on c2, protected by the king on b1, attacked by the black king.
        let pos = Position::from_fen("8/8/8/8/8/3k4/2B5/1K6 w - - 0 1").unwrap();
        assert!(threatened_pieces(&pos, Color::White).is_empty());
        // ... or attacked by a rook, which is worth more.
        let pos = Position::from_fen("6k1/8/8/8/8/2r5/2B5/1K6 w - - 0 1").unwrap();
        assert!(threatened_pieces(&pos, Color::White).is_empty());
        // Unprotected, it is in danger from the king too.
        let pos = Position::from_fen("8/8/8/8/8/3k4/2B5/7K w - - 0 1").unwrap();
        assert_eq!(threatened_pieces(&pos, Color::White).len(), 1);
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
    /// (DEMO_SEED and DEMO_LEVEL change the game and the computer's level).
    #[test]
    #[ignore]
    fn commentary_demo() {
        let env = |name: &str, default: u64| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default);
        let mut rng = Rng::new(env("DEMO_SEED", 3));
        let level = env("DEMO_LEVEL", 3) as u8;
        let mut game = Game::new();
        let mut warned = Vec::new();
        let mut last_idea = None;
        let phrases = Arc::new(Mutex::new(Picker::new(5)));
        while game.outcome().is_none() && game.moves.len() < 40 {
            let before = game.pos;
            let m = engine::choose_move(&before, game.hashes(), 2, &mut rng, &AtomicBool::new(false)).unwrap();
            println!("Player: {}", before.san(m));
            game.play(m);
            let req = TurnRequest {
                human: Color::White,
                level,
                lang: Lang::Ru,
                fog: Fog::Off,
                gender: Gender::Female,
                human_move: Some((before, m)),
                pos: game.pos,
                history: game.hashes().to_vec(),
                game_over: game.outcome().is_some(),
                already_warned: warned.clone(),
                last_idea,
                last_capture: game.moves.len().checked_sub(2).and_then(|i| game.capture(i)),
                seed: rng.next_u64(),
                phrases: phrases.clone(),
            };
            let r = run_turn(req, &AtomicBool::new(false));
            warned = r.summary.warned.clone();
            last_idea = r.summary.idea;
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
