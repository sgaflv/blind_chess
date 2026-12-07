//! Fog of war: which squares the player can see in the blind modes.
//!
//! In blind mode the player sees only their own pieces (the UI also shows
//! the computer's last move). The flashlight adds every square the player's
//! pieces attack or can move to: a ray stops at the first piece it meets,
//! so that piece is seen, but not whatever stands behind it.

use crate::board::{Color, Kind, Position, file_of, rank_of, square};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fog {
    /// Normal chess: everything is visible.
    Off,
    /// The computer's pieces are shadows.
    Blind,
    /// Blind, but the player's pieces light up the squares they reach.
    Flashlight,
}

impl Fog {
    pub fn next(self) -> Fog {
        match self {
            Fog::Off => Fog::Blind,
            Fog::Blind => Fog::Flashlight,
            Fog::Flashlight => Fog::Off,
        }
    }

    /// Squares whose contents `me` can see.
    pub fn sees(self, pos: &Position, me: Color) -> [bool; 64] {
        if self == Fog::Off {
            return [true; 64];
        }
        let lit = if self == Fog::Flashlight { lit(pos, me) } else { [false; 64] };
        std::array::from_fn(|s| lit[s] || pos.board[s].is_some_and(|p| p.color == me))
    }
}

/// Squares lit by the flashlight: everything `me`'s pieces attack, plus
/// the empty squares their pawns can step to.
pub fn lit(pos: &Position, me: Color) -> [bool; 64] {
    const KNIGHT: [(i32, i32); 8] = [(1, 2), (2, 1), (2, -1), (1, -2), (-1, -2), (-2, -1), (-2, 1), (-1, 2)];
    const STRAIGHT: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    const DIAGONAL: [(i32, i32); 4] = [(1, 1), (1, -1), (-1, 1), (-1, -1)];

    let mut out = [false; 64];
    for s in 0..64 {
        let Some(piece) = pos.board[s].filter(|p| p.color == me) else { continue };
        let (f, r) = (file_of(s), rank_of(s));
        let mut ray = |(df, dr): (i32, i32), slide: bool| {
            let (mut x, mut y) = (f + df, r + dr);
            while let Some(t) = square(x, y) {
                out[t] = true;
                if !slide || pos.board[t].is_some() {
                    break;
                }
                x += df;
                y += dr;
            }
        };
        match piece.kind {
            Kind::Knight => KNIGHT.into_iter().for_each(|d| ray(d, false)),
            Kind::Bishop => DIAGONAL.into_iter().for_each(|d| ray(d, true)),
            Kind::Rook => STRAIGHT.into_iter().for_each(|d| ray(d, true)),
            Kind::Queen => STRAIGHT.into_iter().chain(DIAGONAL).for_each(|d| ray(d, true)),
            Kind::King => STRAIGHT.into_iter().chain(DIAGONAL).for_each(|d| ray(d, false)),
            Kind::Pawn => {
                let dir = if me == Color::White { 1 } else { -1 };
                ray((1, dir), false);
                ray((-1, dir), false);
                // Forward steps only light empty squares: a pawn can't take
                // what stands in front of it.
                let start = if me == Color::White { 1 } else { 6 };
                for step in 1..=if r == start { 2 } else { 1 } {
                    match square(f, r + dir * step) {
                        Some(t) if pos.board[t].is_none() => out[t] = true,
                        _ => break,
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::parse_square;

    fn sq(name: &str) -> usize {
        parse_square(name).unwrap()
    }

    #[test]
    fn rook_sees_first_piece_but_not_behind_it() {
        // White rook a1, black knight a5, black queen a8.
        let pos = Position::from_fen("q3k3/8/8/n7/8/8/8/R3K3 w - - 0 1").unwrap();
        let seen = Fog::Flashlight.sees(&pos, Color::White);
        assert!(seen[sq("a4")] && seen[sq("a5")]);
        assert!(!seen[sq("a6")] && !seen[sq("a8")]);
        assert!(!Fog::Blind.sees(&pos, Color::White)[sq("a5")]);
        assert!(Fog::Off.sees(&pos, Color::White)[sq("a8")]);
    }

    #[test]
    fn pawn_lights_diagonals_and_free_steps() {
        // White pawn e2 with a black knight on e4 two squares ahead.
        let pos = Position::from_fen("4k3/8/8/8/4n3/8/4P3/4K3 w - - 0 1").unwrap();
        let lit = lit(&pos, Color::White);
        assert!(lit[sq("d3")] && lit[sq("f3")] && lit[sq("e3")]);
        assert!(!lit[sq("e4")], "a pawn can't capture straight ahead");
    }
}
