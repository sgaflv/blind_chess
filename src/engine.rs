//! A small alpha-beta engine: iterative deepening, quiescence search,
//! MVV-LVA + killer move ordering, material + piece-square evaluation.

use crate::board::{Color, Kind, Move, Position, file_of, rank_of};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const INF: i32 = 1_000_000;
const MATE: i32 = 100_000;
const MAX_PLY: usize = 128;

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_depth: i32,
    pub max_time: Duration,
}

/// Picks a move for the side to move. `history` holds the hashes of all game
/// positions (including the current one) for repetition detection.
pub fn best_move(pos: &Position, history: &[u64], limits: Limits, stop: &AtomicBool) -> Option<Move> {
    let mut root_moves = pos.legal_moves();
    if root_moves.len() <= 1 {
        return root_moves.first().copied();
    }
    let start = Instant::now();
    let mut s = Searcher {
        nodes: 0,
        deadline: start + limits.max_time,
        stop,
        aborted: false,
        path: history.to_vec(),
        killers: [[None; 2]; MAX_PLY],
    };
    order_moves(pos, &mut root_moves, None);

    let mut best = root_moves[0];
    for depth in 1..=limits.max_depth {
        let mut alpha = -INF;
        let mut best_idx = None;
        for (i, &m) in root_moves.iter().enumerate() {
            let child = pos.make_move(m);
            let score = -s.negamax(&child, depth - 1, 1, -INF, -alpha);
            if s.aborted {
                break;
            }
            if score > alpha {
                alpha = score;
                best_idx = Some(i);
            }
        }
        // Even an interrupted iteration is usable: the previous best move is
        // searched first, so anything that beat it is genuinely better.
        if let Some(i) = best_idx {
            let m = root_moves.remove(i);
            root_moves.insert(0, m);
            best = m;
        }
        if s.aborted || alpha.abs() >= MATE - MAX_PLY as i32 || start.elapsed() * 2 > limits.max_time {
            break;
        }
    }
    Some(best)
}

struct Searcher<'a> {
    nodes: u64,
    deadline: Instant,
    stop: &'a AtomicBool,
    aborted: bool,
    /// Hashes of game history plus the current search line.
    path: Vec<u64>,
    killers: [[Option<Move>; 2]; MAX_PLY],
}

impl Searcher<'_> {
    fn check_time(&mut self) -> bool {
        self.nodes += 1;
        if self.nodes % 2048 == 0 && (Instant::now() >= self.deadline || self.stop.load(Ordering::Relaxed)) {
            self.aborted = true;
        }
        self.aborted
    }

    fn is_repetition(&self, pos: &Position, hash: u64) -> bool {
        self.path.iter().rev().take(pos.halfmove as usize + 1).any(|&h| h == hash)
    }

    fn negamax(&mut self, pos: &Position, depth: i32, ply: usize, mut alpha: i32, beta: i32) -> i32 {
        if self.check_time() {
            return 0;
        }
        let hash = pos.hash();
        if pos.halfmove >= 100 || self.is_repetition(pos, hash) {
            return 0;
        }
        if ply >= MAX_PLY - 1 {
            return evaluate(pos);
        }
        let in_check = pos.in_check(pos.side);
        let depth = if in_check { depth + 1 } else { depth };
        if depth <= 0 {
            return self.quiesce(pos, ply, alpha, beta);
        }

        let mut moves = Vec::with_capacity(48);
        pos.pseudo_moves(&mut moves);
        order_moves(pos, &mut moves, Some(&self.killers[ply]));

        self.path.push(hash);
        let mut legal = 0;
        for m in moves {
            let child = pos.make_move(m);
            if child.in_check(pos.side) {
                continue;
            }
            legal += 1;
            let score = -self.negamax(&child, depth - 1, ply + 1, -beta, -alpha);
            if self.aborted {
                break;
            }
            if score >= beta {
                if !is_tactical(pos, m) && self.killers[ply][0] != Some(m) {
                    self.killers[ply][1] = self.killers[ply][0];
                    self.killers[ply][0] = Some(m);
                }
                self.path.pop();
                return beta;
            }
            alpha = alpha.max(score);
        }
        self.path.pop();
        if self.aborted {
            return 0;
        }
        if legal == 0 {
            return if in_check { -MATE + ply as i32 } else { 0 };
        }
        alpha
    }

    fn quiesce(&mut self, pos: &Position, ply: usize, mut alpha: i32, beta: i32) -> i32 {
        if self.check_time() {
            return 0;
        }
        let stand_pat = evaluate(pos);
        if stand_pat >= beta || ply >= MAX_PLY - 1 {
            return stand_pat;
        }
        alpha = alpha.max(stand_pat);

        let mut moves = Vec::with_capacity(32);
        pos.pseudo_moves(&mut moves);
        moves.retain(|&m| is_tactical(pos, m));
        order_moves(pos, &mut moves, None);

        for m in moves {
            let child = pos.make_move(m);
            if child.in_check(pos.side) {
                continue;
            }
            let score = -self.quiesce(&child, ply + 1, -beta, -alpha);
            if self.aborted {
                return 0;
            }
            if score >= beta {
                return beta;
            }
            alpha = alpha.max(score);
        }
        alpha
    }
}

fn is_capture(pos: &Position, m: Move) -> bool {
    pos.board[m.to].is_some()
        || (pos.ep == Some(m.to) && pos.board[m.from].is_some_and(|p| p.kind == Kind::Pawn))
}

fn is_tactical(pos: &Position, m: Move) -> bool {
    is_capture(pos, m) || m.promo == Some(Kind::Queen)
}

fn order_moves(pos: &Position, moves: &mut [Move], killers: Option<&[Option<Move>; 2]>) {
    moves.sort_by_cached_key(|&m| {
        let mut score = 0;
        if is_capture(pos, m) {
            let victim = pos.board[m.to].map_or(100, |p| value(p.kind));
            let attacker = pos.board[m.from].map_or(0, |p| value(p.kind));
            score += 100_000 + victim * 10 - attacker / 10;
        }
        if let Some(k) = m.promo {
            score += 90_000 + value(k);
        }
        if let Some(k) = killers {
            if k[0] == Some(m) {
                score += 80_000;
            } else if k[1] == Some(m) {
                score += 70_000;
            }
        }
        -score
    });
}

pub fn value(kind: Kind) -> i32 {
    match kind {
        Kind::Pawn => 100,
        Kind::Knight => 320,
        Kind::Bishop => 330,
        Kind::Rook => 500,
        Kind::Queen => 900,
        Kind::King => 0,
    }
}

/// Static evaluation in centipawns from the side to move's point of view.
pub fn evaluate(pos: &Position) -> i32 {
    // Game phase: 24 at the start, 0 with only kings and pawns left.
    let mut phase = 0;
    let mut material = [0; 2];
    let mut bishops = [0; 2];
    for p in pos.board.iter().flatten() {
        phase += match p.kind {
            Kind::Knight | Kind::Bishop => 1,
            Kind::Rook => 2,
            Kind::Queen => 4,
            _ => 0,
        };
        material[p.color as usize] += value(p.kind);
        if p.kind == Kind::Bishop {
            bishops[p.color as usize] += 1;
        }
    }
    let phase = phase.min(24);

    let mut score = 0;
    for (s, p) in pos.board.iter().enumerate() {
        let Some(p) = p else { continue };
        // Tables are written from White's view with rank 8 first.
        let idx = match p.color {
            Color::White => (7 - rank_of(s)) as usize * 8 + file_of(s) as usize,
            Color::Black => s,
        };
        let pst = match p.kind {
            Kind::Pawn => PAWN_PST[idx],
            Kind::Knight => KNIGHT_PST[idx],
            Kind::Bishop => BISHOP_PST[idx],
            Kind::Rook => ROOK_PST[idx],
            Kind::Queen => QUEEN_PST[idx],
            Kind::King => (KING_MID_PST[idx] * phase + KING_END_PST[idx] * (24 - phase)) / 24,
        };
        let v = value(p.kind) + pst;
        score += if p.color == Color::White { v } else { -v };
    }
    for c in [Color::White, Color::Black] {
        if bishops[c as usize] >= 2 {
            score += if c == Color::White { 30 } else { -30 };
        }
    }

    // Mop-up: with a clear material lead in the endgame, drive the enemy
    // king to the edge and bring our own king closer.
    let lead = material[0] - material[1];
    if phase <= 8 && lead.abs() >= 300 {
        let (winner, loser) = if lead > 0 { (Color::White, Color::Black) } else { (Color::Black, Color::White) };
        if let (Some(wk), Some(lk)) = (pos.king_square(winner), pos.king_square(loser)) {
            let center_dist = (2 * file_of(lk) - 7).abs() / 2 + (2 * rank_of(lk) - 7).abs() / 2;
            let king_dist = (file_of(wk) - file_of(lk)).abs() + (rank_of(wk) - rank_of(lk)).abs();
            let bonus = center_dist * 10 + (14 - king_dist) * 4;
            score += if winner == Color::White { bonus } else { -bonus };
        }
    }

    if pos.side == Color::White { score } else { -score }
}

#[rustfmt::skip]
const PAWN_PST: [i32; 64] = [
     0,  0,  0,  0,  0,  0,  0,  0,
    50, 50, 50, 50, 50, 50, 50, 50,
    10, 10, 20, 30, 30, 20, 10, 10,
     5,  5, 10, 25, 25, 10,  5,  5,
     0,  0,  0, 20, 20,  0,  0,  0,
     5, -5,-10,  0,  0,-10, -5,  5,
     5, 10, 10,-20,-20, 10, 10,  5,
     0,  0,  0,  0,  0,  0,  0,  0,
];
#[rustfmt::skip]
const KNIGHT_PST: [i32; 64] = [
    -50,-40,-30,-30,-30,-30,-40,-50,
    -40,-20,  0,  0,  0,  0,-20,-40,
    -30,  0, 10, 15, 15, 10,  0,-30,
    -30,  5, 15, 20, 20, 15,  5,-30,
    -30,  0, 15, 20, 20, 15,  0,-30,
    -30,  5, 10, 15, 15, 10,  5,-30,
    -40,-20,  0,  5,  5,  0,-20,-40,
    -50,-40,-30,-30,-30,-30,-40,-50,
];
#[rustfmt::skip]
const BISHOP_PST: [i32; 64] = [
    -20,-10,-10,-10,-10,-10,-10,-20,
    -10,  0,  0,  0,  0,  0,  0,-10,
    -10,  0,  5, 10, 10,  5,  0,-10,
    -10,  5,  5, 10, 10,  5,  5,-10,
    -10,  0, 10, 10, 10, 10,  0,-10,
    -10, 10, 10, 10, 10, 10, 10,-10,
    -10,  5,  0,  0,  0,  0,  5,-10,
    -20,-10,-10,-10,-10,-10,-10,-20,
];
#[rustfmt::skip]
const ROOK_PST: [i32; 64] = [
     0,  0,  0,  0,  0,  0,  0,  0,
     5, 10, 10, 10, 10, 10, 10,  5,
    -5,  0,  0,  0,  0,  0,  0, -5,
    -5,  0,  0,  0,  0,  0,  0, -5,
    -5,  0,  0,  0,  0,  0,  0, -5,
    -5,  0,  0,  0,  0,  0,  0, -5,
    -5,  0,  0,  0,  0,  0,  0, -5,
     0,  0,  0,  5,  5,  0,  0,  0,
];
#[rustfmt::skip]
const QUEEN_PST: [i32; 64] = [
    -20,-10,-10, -5, -5,-10,-10,-20,
    -10,  0,  0,  0,  0,  0,  0,-10,
    -10,  0,  5,  5,  5,  5,  0,-10,
     -5,  0,  5,  5,  5,  5,  0, -5,
      0,  0,  5,  5,  5,  5,  0, -5,
    -10,  5,  5,  5,  5,  5,  0,-10,
    -10,  0,  5,  0,  0,  0,  0,-10,
    -20,-10,-10, -5, -5,-10,-10,-20,
];
#[rustfmt::skip]
const KING_MID_PST: [i32; 64] = [
    -30,-40,-40,-50,-50,-40,-40,-30,
    -30,-40,-40,-50,-50,-40,-40,-30,
    -30,-40,-40,-50,-50,-40,-40,-30,
    -30,-40,-40,-50,-50,-40,-40,-30,
    -20,-30,-30,-40,-40,-30,-30,-20,
    -10,-20,-20,-20,-20,-20,-20,-10,
     20, 20,  0,  0,  0,  0, 20, 20,
     20, 30, 10,  0,  0, 10, 30, 20,
];
#[rustfmt::skip]
const KING_END_PST: [i32; 64] = [
    -50,-40,-30,-20,-20,-30,-40,-50,
    -30,-20,-10,  0,  0,-10,-20,-30,
    -30,-10, 20, 30, 30, 20,-10,-30,
    -30,-10, 30, 40, 40, 30,-10,-30,
    -30,-10, 30, 40, 40, 30,-10,-30,
    -30,-10, 20, 30, 30, 20,-10,-30,
    -30,-30,  0,  0,  0,  0,-30,-30,
    -50,-30,-30,-30,-30,-30,-30,-50,
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::parse_square;

    fn search(fen: &str, depth: i32) -> Move {
        let pos = Position::from_fen(fen).unwrap();
        let limits = Limits { max_depth: depth, max_time: Duration::from_secs(10) };
        best_move(&pos, &[pos.hash()], limits, &AtomicBool::new(false)).unwrap()
    }

    #[test]
    fn finds_mate_in_one() {
        // Back-rank mate: Ra8#.
        let m = search("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1", 3);
        assert_eq!(m.to, parse_square("a8").unwrap());
    }

    #[test]
    fn takes_free_queen() {
        let m = search("4k3/8/8/3q4/8/8/8/3RK3 w - - 0 1", 3);
        assert_eq!(m.to, parse_square("d5").unwrap());
    }
}

#[cfg(test)]
mod selfplay {
    use super::*;
    use crate::game::Game;

    /// Engine vs engine sanity game: `cargo test --release selfplay -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn selfplay_game() {
        let mut game = Game::new();
        let limits = Limits { max_depth: 4, max_time: Duration::from_millis(1500) };
        while game.outcome().is_none() && game.moves.len() < 200 {
            let t = Instant::now();
            let m = best_move(&game.pos, game.hashes(), limits, &AtomicBool::new(false)).unwrap();
            game.play(m);
            println!("{:>3} {:<8} {:?}", game.moves.len(), game.moves.last().unwrap().san, t.elapsed());
        }
        println!("{:?}", game.outcome());
    }
}
