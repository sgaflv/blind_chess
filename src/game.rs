//! Game state: the current position plus history, for undo and draw rules.

use crate::board::{Color, Move, Position};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    Checkmate { winner: Color },
    Stalemate,
    FiftyMoves,
    Repetition,
    InsufficientMaterial,
}

impl Outcome {
    pub fn describe(self) -> String {
        match self {
            Outcome::Checkmate { winner } => format!("Checkmate - {} wins", winner.name()),
            Outcome::Stalemate => "Draw by stalemate".into(),
            Outcome::FiftyMoves => "Draw by 50-move rule".into(),
            Outcome::Repetition => "Draw by repetition".into(),
            Outcome::InsufficientMaterial => "Draw - insufficient material".into(),
        }
    }
}

pub struct Played {
    pub mv: Move,
    pub san: String,
}

pub struct Game {
    pub pos: Position,
    /// Positions before each played move.
    positions: Vec<Position>,
    pub moves: Vec<Played>,
    /// Hashes of every position so far, including the current one.
    hashes: Vec<u64>,
}

impl Game {
    pub fn new() -> Self {
        let pos = Position::start();
        Game { pos, positions: Vec::new(), moves: Vec::new(), hashes: vec![pos.hash()] }
    }

    pub fn hashes(&self) -> &[u64] {
        &self.hashes
    }

    pub fn last_move(&self) -> Option<Move> {
        self.moves.last().map(|p| p.mv)
    }

    pub fn play(&mut self, mv: Move) {
        let san = self.pos.san(mv);
        self.positions.push(self.pos);
        self.pos = self.pos.make_move(mv);
        self.hashes.push(self.pos.hash());
        self.moves.push(Played { mv, san });
    }

    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.positions.pop() else { return false };
        self.pos = prev;
        self.moves.pop();
        self.hashes.pop();
        true
    }

    pub fn outcome(&self) -> Option<Outcome> {
        if self.pos.legal_moves().is_empty() {
            return Some(if self.pos.in_check(self.pos.side) {
                Outcome::Checkmate { winner: self.pos.side.opp() }
            } else {
                Outcome::Stalemate
            });
        }
        if self.pos.halfmove >= 100 {
            return Some(Outcome::FiftyMoves);
        }
        let current = self.pos.hash();
        if self.hashes.iter().filter(|&&h| h == current).count() >= 3 {
            return Some(Outcome::Repetition);
        }
        if self.pos.insufficient_material() {
            return Some(Outcome::InsufficientMaterial);
        }
        None
    }
}
