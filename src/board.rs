//! Board representation, move generation and the rules of chess.
//!
//! Deliberately simple (an 8x8 mailbox, copy-make) so the rules are easy to
//! read and adjust. Squares are numbered 0..64 with a1 = 0, h1 = 7, h8 = 63.

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Color {
    White,
    Black,
}

impl Color {
    pub fn opp(self) -> Color {
        match self {
            Color::White => Color::Black,
            Color::Black => Color::White,
        }
    }

    /// Rank direction pawns of this color move in.
    pub fn forward(self) -> i32 {
        match self {
            Color::White => 1,
            Color::Black => -1,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Color::White => "White",
            Color::Black => "Black",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Kind {
    Pawn,
    Knight,
    Bishop,
    Rook,
    Queen,
    King,
}

impl Kind {
    pub fn letter(self) -> char {
        match self {
            Kind::Pawn => 'P',
            Kind::Knight => 'N',
            Kind::Bishop => 'B',
            Kind::Rook => 'R',
            Kind::Queen => 'Q',
            Kind::King => 'K',
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Pawn => "pawn",
            Kind::Knight => "knight",
            Kind::Bishop => "bishop",
            Kind::Rook => "rook",
            Kind::Queen => "queen",
            Kind::King => "king",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Piece {
    pub color: Color,
    pub kind: Kind,
}

impl Piece {
    pub const fn new(color: Color, kind: Kind) -> Self {
        Piece { color, kind }
    }

    fn index(self) -> usize {
        self.color as usize * 6 + self.kind as usize
    }
}

pub type Square = usize;

pub fn square(file: i32, rank: i32) -> Option<Square> {
    if (0..8).contains(&file) && (0..8).contains(&rank) {
        Some((rank * 8 + file) as Square)
    } else {
        None
    }
}

pub fn file_of(s: Square) -> i32 {
    (s % 8) as i32
}

pub fn rank_of(s: Square) -> i32 {
    (s / 8) as i32
}

pub fn square_name(s: Square) -> String {
    format!("{}{}", (b'a' + file_of(s) as u8) as char, rank_of(s) + 1)
}

pub fn parse_square(name: &str) -> Option<Square> {
    let b = name.as_bytes();
    if b.len() != 2 {
        return None;
    }
    square(b[0] as i32 - b'a' as i32, b[1] as i32 - b'1' as i32)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Move {
    pub from: Square,
    pub to: Square,
    pub promo: Option<Kind>,
}

impl Move {
    pub fn new(from: Square, to: Square) -> Self {
        Move { from, to, promo: None }
    }
}

pub const WHITE_KINGSIDE: u8 = 1;
pub const WHITE_QUEENSIDE: u8 = 2;
pub const BLACK_KINGSIDE: u8 = 4;
pub const BLACK_QUEENSIDE: u8 = 8;

const KNIGHT_STEPS: [(i32, i32); 8] = [(1, 2), (2, 1), (2, -1), (1, -2), (-1, -2), (-2, -1), (-2, 1), (-1, 2)];
const KING_STEPS: [(i32, i32); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];
const BISHOP_DIRS: [(i32, i32); 4] = [(1, 1), (1, -1), (-1, 1), (-1, -1)];
const ROOK_DIRS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
const PROMOTIONS: [Kind; 4] = [Kind::Queen, Kind::Rook, Kind::Bishop, Kind::Knight];

pub const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Position {
    pub board: [Option<Piece>; 64],
    pub side: Color,
    pub castling: u8,
    pub ep: Option<Square>,
    pub halfmove: u32,
    pub fullmove: u32,
}

impl Position {
    pub fn start() -> Self {
        Self::from_fen(START_FEN).expect("valid start FEN")
    }

    pub fn from_fen(fen: &str) -> Result<Self, String> {
        let parts: Vec<&str> = fen.split_whitespace().collect();
        if parts.len() < 4 {
            return Err("FEN needs at least 4 fields".into());
        }
        let mut board = [None; 64];
        let (mut file, mut rank) = (0, 7);
        for c in parts[0].chars() {
            match c {
                '/' => {
                    rank -= 1;
                    file = 0;
                }
                '1'..='8' => file += c as i32 - '0' as i32,
                _ => {
                    let color = if c.is_ascii_uppercase() { Color::White } else { Color::Black };
                    let kind = match c.to_ascii_lowercase() {
                        'p' => Kind::Pawn,
                        'n' => Kind::Knight,
                        'b' => Kind::Bishop,
                        'r' => Kind::Rook,
                        'q' => Kind::Queen,
                        'k' => Kind::King,
                        _ => return Err(format!("bad piece '{c}'")),
                    };
                    let s = square(file, rank).ok_or("piece off board")?;
                    board[s] = Some(Piece::new(color, kind));
                    file += 1;
                }
            }
        }
        let side = match parts[1] {
            "w" => Color::White,
            "b" => Color::Black,
            s => return Err(format!("bad side '{s}'")),
        };
        let mut castling = 0;
        for c in parts[2].chars() {
            castling |= match c {
                'K' => WHITE_KINGSIDE,
                'Q' => WHITE_QUEENSIDE,
                'k' => BLACK_KINGSIDE,
                'q' => BLACK_QUEENSIDE,
                '-' => 0,
                _ => return Err(format!("bad castling '{c}'")),
            };
        }
        let ep = match parts[3] {
            "-" => None,
            s => Some(parse_square(s).ok_or("bad en passant square")?),
        };
        Ok(Position {
            board,
            side,
            castling,
            ep,
            halfmove: parts.get(4).and_then(|s| s.parse().ok()).unwrap_or(0),
            fullmove: parts.get(5).and_then(|s| s.parse().ok()).unwrap_or(1),
        })
    }

    pub fn king_square(&self, color: Color) -> Option<Square> {
        let king = Some(Piece::new(color, Kind::King));
        (0..64).find(|&s| self.board[s] == king)
    }

    /// Is square `s` attacked by any piece of color `by`?
    pub fn is_attacked(&self, s: Square, by: Color) -> bool {
        let (f, r) = (file_of(s), rank_of(s));
        let has = |file, rank, kind| square(file, rank).is_some_and(|t| self.board[t] == Some(Piece::new(by, kind)));

        let back = -by.forward();
        if has(f - 1, r + back, Kind::Pawn) || has(f + 1, r + back, Kind::Pawn) {
            return true;
        }
        if KNIGHT_STEPS.iter().any(|&(df, dr)| has(f + df, r + dr, Kind::Knight)) {
            return true;
        }
        if KING_STEPS.iter().any(|&(df, dr)| has(f + df, r + dr, Kind::King)) {
            return true;
        }
        for (dirs, slider) in [(BISHOP_DIRS, Kind::Bishop), (ROOK_DIRS, Kind::Rook)] {
            for (df, dr) in dirs {
                let (mut x, mut y) = (f + df, r + dr);
                while let Some(t) = square(x, y) {
                    if let Some(p) = self.board[t] {
                        if p.color == by && (p.kind == slider || p.kind == Kind::Queen) {
                            return true;
                        }
                        break;
                    }
                    x += df;
                    y += dr;
                }
            }
        }
        false
    }

    /// Squares of all pieces of color `by` that attack square `s`.
    pub fn attackers(&self, s: Square, by: Color) -> Vec<Square> {
        let (f, r) = (file_of(s), rank_of(s));
        let mut out = Vec::new();
        let mut add_if = |file: i32, rank: i32, kinds: &[Kind]| {
            if let Some(t) = square(file, rank)
                && self.board[t].is_some_and(|p| p.color == by && kinds.contains(&p.kind))
            {
                out.push(t);
            }
        };
        let back = -by.forward();
        add_if(f - 1, r + back, &[Kind::Pawn]);
        add_if(f + 1, r + back, &[Kind::Pawn]);
        for (df, dr) in KNIGHT_STEPS {
            add_if(f + df, r + dr, &[Kind::Knight]);
        }
        for (df, dr) in KING_STEPS {
            add_if(f + df, r + dr, &[Kind::King]);
        }
        for (dirs, slider) in [(BISHOP_DIRS, Kind::Bishop), (ROOK_DIRS, Kind::Rook)] {
            for (df, dr) in dirs {
                let (mut x, mut y) = (f + df, r + dr);
                while let Some(t) = square(x, y) {
                    if let Some(p) = self.board[t] {
                        if p.color == by && (p.kind == slider || p.kind == Kind::Queen) {
                            out.push(t);
                        }
                        break;
                    }
                    x += df;
                    y += dr;
                }
            }
        }
        out
    }

    pub fn to_fen(&self) -> String {
        let mut fen = String::new();
        for rank in (0..8).rev() {
            let mut empty = 0;
            for file in 0..8 {
                match self.board[square(file, rank).unwrap()] {
                    None => empty += 1,
                    Some(p) => {
                        if empty > 0 {
                            fen.push_str(&empty.to_string());
                            empty = 0;
                        }
                        let c = p.kind.letter();
                        fen.push(if p.color == Color::White { c } else { c.to_ascii_lowercase() });
                    }
                }
            }
            if empty > 0 {
                fen.push_str(&empty.to_string());
            }
            if rank > 0 {
                fen.push('/');
            }
        }
        let mut castling: String = [(WHITE_KINGSIDE, 'K'), (WHITE_QUEENSIDE, 'Q'), (BLACK_KINGSIDE, 'k'), (BLACK_QUEENSIDE, 'q')]
            .iter()
            .filter(|(bit, _)| self.castling & bit != 0)
            .map(|&(_, c)| c)
            .collect();
        if castling.is_empty() {
            castling.push('-');
        }
        let side = if self.side == Color::White { 'w' } else { 'b' };
        let ep = self.ep.map_or("-".to_owned(), square_name);
        format!("{fen} {side} {castling} {ep} {} {}", self.halfmove, self.fullmove)
    }

    /// Text diagram from White's side: uppercase = White, '.' = empty.
    pub fn ascii(&self) -> String {
        let mut s = String::new();
        for rank in (0..8).rev() {
            s.push_str(&format!("{} ", rank + 1));
            for file in 0..8 {
                let c = match self.board[square(file, rank).unwrap()] {
                    None => '.',
                    Some(p) if p.color == Color::White => p.kind.letter(),
                    Some(p) => p.kind.letter().to_ascii_lowercase(),
                };
                s.push(c);
                s.push(' ');
            }
            s.push('\n');
        }
        s.push_str("  a b c d e f g h\n");
        s
    }

    pub fn in_check(&self, color: Color) -> bool {
        self.king_square(color).is_some_and(|k| self.is_attacked(k, color.opp()))
    }

    /// Moves that obey piece movement rules but may leave the own king in check.
    pub fn pseudo_moves(&self, out: &mut Vec<Move>) {
        for from in 0..64 {
            let Some(p) = self.board[from] else { continue };
            if p.color != self.side {
                continue;
            }
            match p.kind {
                Kind::Pawn => self.pawn_moves(from, out),
                Kind::Knight => self.step_moves(from, &KNIGHT_STEPS, out),
                Kind::Bishop => self.slide_moves(from, &BISHOP_DIRS, out),
                Kind::Rook => self.slide_moves(from, &ROOK_DIRS, out),
                Kind::Queen => {
                    self.slide_moves(from, &BISHOP_DIRS, out);
                    self.slide_moves(from, &ROOK_DIRS, out);
                }
                Kind::King => {
                    self.step_moves(from, &KING_STEPS, out);
                    self.castling_moves(from, out);
                }
            }
        }
    }

    pub fn legal_moves(&self) -> Vec<Move> {
        let mut moves = Vec::with_capacity(64);
        self.pseudo_moves(&mut moves);
        moves.retain(|&m| !self.make_move(m).in_check(self.side));
        moves
    }

    fn pawn_moves(&self, from: Square, out: &mut Vec<Move>) {
        let us = self.side;
        let (f, r) = (file_of(from), rank_of(from));
        let fwd = us.forward();
        let start_rank = if us == Color::White { 1 } else { 6 };
        let last_rank = if us == Color::White { 7 } else { 0 };
        let push = |out: &mut Vec<Move>, to: Square| {
            if rank_of(to) == last_rank {
                out.extend(PROMOTIONS.iter().map(|&k| Move { from, to, promo: Some(k) }));
            } else {
                out.push(Move::new(from, to));
            }
        };

        if let Some(to) = square(f, r + fwd)
            && self.board[to].is_none()
        {
            push(out, to);
            if r == start_rank
                && let Some(to2) = square(f, r + 2 * fwd)
                && self.board[to2].is_none()
            {
                out.push(Move::new(from, to2));
            }
        }
        for df in [-1, 1] {
            if let Some(to) = square(f + df, r + fwd) {
                match self.board[to] {
                    Some(q) if q.color != us => push(out, to),
                    None if self.ep == Some(to) => push(out, to),
                    _ => {}
                }
            }
        }
    }

    fn step_moves(&self, from: Square, steps: &[(i32, i32)], out: &mut Vec<Move>) {
        let (f, r) = (file_of(from), rank_of(from));
        for &(df, dr) in steps {
            if let Some(to) = square(f + df, r + dr)
                && self.board[to].is_none_or(|p| p.color != self.side)
            {
                out.push(Move::new(from, to));
            }
        }
    }

    fn slide_moves(&self, from: Square, dirs: &[(i32, i32)], out: &mut Vec<Move>) {
        let (f, r) = (file_of(from), rank_of(from));
        for &(df, dr) in dirs {
            let (mut x, mut y) = (f + df, r + dr);
            while let Some(to) = square(x, y) {
                match self.board[to] {
                    None => out.push(Move::new(from, to)),
                    Some(p) => {
                        if p.color != self.side {
                            out.push(Move::new(from, to));
                        }
                        break;
                    }
                }
                x += df;
                y += dr;
            }
        }
    }

    fn castling_moves(&self, from: Square, out: &mut Vec<Move>) {
        let us = self.side;
        let them = us.opp();
        let (base, kingside, queenside) = match us {
            Color::White => (0, WHITE_KINGSIDE, WHITE_QUEENSIDE),
            Color::Black => (56, BLACK_KINGSIDE, BLACK_QUEENSIDE),
        };
        if from != base + 4 {
            return;
        }
        let rook = Some(Piece::new(us, Kind::Rook));
        let empty = |s: Square| self.board[s].is_none();
        // The destination square is checked by the legality filter.
        if self.castling & kingside != 0
            && empty(base + 5)
            && empty(base + 6)
            && self.board[base + 7] == rook
            && !self.is_attacked(base + 4, them)
            && !self.is_attacked(base + 5, them)
        {
            out.push(Move::new(from, base + 6));
        }
        if self.castling & queenside != 0
            && empty(base + 3)
            && empty(base + 2)
            && empty(base + 1)
            && self.board[base] == rook
            && !self.is_attacked(base + 4, them)
            && !self.is_attacked(base + 3, them)
        {
            out.push(Move::new(from, base + 2));
        }
    }

    /// Returns the position after `m`. `m` must be at least pseudo-legal.
    pub fn make_move(&self, m: Move) -> Position {
        let mut p = *self;
        let piece = self.board[m.from].expect("make_move: no piece on from-square");
        let us = piece.color;
        let captured = self.board[m.to];

        p.board[m.from] = None;
        p.ep = None;
        p.halfmove = if piece.kind == Kind::Pawn || captured.is_some() { 0 } else { self.halfmove + 1 };

        match piece.kind {
            Kind::Pawn => {
                if self.ep == Some(m.to) && captured.is_none() && file_of(m.from) != file_of(m.to) {
                    p.board[square(file_of(m.to), rank_of(m.from)).unwrap()] = None;
                }
                if (rank_of(m.to) - rank_of(m.from)).abs() == 2 {
                    // Only record the en passant square if a capture is possible,
                    // so that repetition detection is not confused by it.
                    let enemy_pawn = Some(Piece::new(us.opp(), Kind::Pawn));
                    let capturable = [-1, 1].iter().any(|df| {
                        square(file_of(m.to) + df, rank_of(m.to)).is_some_and(|s| self.board[s] == enemy_pawn)
                    });
                    if capturable {
                        p.ep = Some((m.from + m.to) / 2);
                    }
                }
            }
            Kind::King if (file_of(m.to) - file_of(m.from)).abs() == 2 => {
                let base = m.from - file_of(m.from) as usize;
                let (rook_from, rook_to) = if file_of(m.to) == 6 { (base + 7, base + 5) } else { (base, base + 3) };
                p.board[rook_to] = p.board[rook_from].take();
            }
            _ => {}
        }

        p.board[m.to] = Some(match m.promo {
            Some(kind) => Piece::new(us, kind),
            None => piece,
        });
        p.castling &= !(castling_lost(m.from) | castling_lost(m.to));
        if us == Color::Black {
            p.fullmove += 1;
        }
        p.side = us.opp();
        p
    }

    pub fn hash(&self) -> u64 {
        let z = &ZOBRIST;
        let mut h = 0;
        for (s, p) in self.board.iter().enumerate() {
            if let Some(p) = p {
                h ^= z.pieces[p.index()][s];
            }
        }
        if self.side == Color::Black {
            h ^= z.black_to_move;
        }
        h ^= z.castling[self.castling as usize];
        if let Some(ep) = self.ep {
            h ^= z.ep_file[file_of(ep) as usize];
        }
        h
    }

    /// Standard algebraic notation for a legal move in this position.
    pub fn san(&self, m: Move) -> String {
        let piece = self.board[m.from].expect("san: no piece on from-square");
        let mut s = String::new();
        if piece.kind == Kind::King && (file_of(m.to) - file_of(m.from)).abs() == 2 {
            s.push_str(if file_of(m.to) == 6 { "O-O" } else { "O-O-O" });
        } else {
            let capture = self.board[m.to].is_some() || (piece.kind == Kind::Pawn && file_of(m.from) != file_of(m.to));
            if piece.kind == Kind::Pawn {
                if capture {
                    s.push((b'a' + file_of(m.from) as u8) as char);
                }
            } else {
                s.push(piece.kind.letter());
                let rivals: Vec<Move> = self
                    .legal_moves()
                    .into_iter()
                    .filter(|o| o.to == m.to && o.from != m.from && self.board[o.from] == Some(piece))
                    .collect();
                if !rivals.is_empty() {
                    let same_file = rivals.iter().any(|o| file_of(o.from) == file_of(m.from));
                    let same_rank = rivals.iter().any(|o| rank_of(o.from) == rank_of(m.from));
                    let name = square_name(m.from);
                    if !same_file {
                        s.push_str(&name[..1]);
                    } else if !same_rank {
                        s.push_str(&name[1..]);
                    } else {
                        s.push_str(&name);
                    }
                }
            }
            if capture {
                s.push('x');
            }
            s.push_str(&square_name(m.to));
            if let Some(k) = m.promo {
                s.push('=');
                s.push(k.letter());
            }
        }
        let next = self.make_move(m);
        if next.in_check(next.side) {
            s.push(if next.legal_moves().is_empty() { '#' } else { '+' });
        }
        s
    }

    /// Neither side can possibly checkmate (K v K, K+minor v K, bishops all on one color).
    pub fn insufficient_material(&self) -> bool {
        let mut minors = 0;
        let mut bishop_colors = [false; 2];
        let mut only_bishops = true;
        for (s, p) in self.board.iter().enumerate() {
            let Some(p) = p else { continue };
            match p.kind {
                Kind::King => {}
                Kind::Knight => {
                    minors += 1;
                    only_bishops = false;
                }
                Kind::Bishop => {
                    minors += 1;
                    bishop_colors[((file_of(s) + rank_of(s)) % 2) as usize] = true;
                }
                _ => return false,
            }
        }
        minors <= 1 || (only_bishops && !(bishop_colors[0] && bishop_colors[1]))
    }
}

fn castling_lost(s: Square) -> u8 {
    match s {
        0 => WHITE_QUEENSIDE,
        7 => WHITE_KINGSIDE,
        4 => WHITE_KINGSIDE | WHITE_QUEENSIDE,
        56 => BLACK_QUEENSIDE,
        63 => BLACK_KINGSIDE,
        60 => BLACK_KINGSIDE | BLACK_QUEENSIDE,
        _ => 0,
    }
}

struct Zobrist {
    pieces: [[u64; 64]; 12],
    black_to_move: u64,
    castling: [u64; 16],
    ep_file: [u64; 8],
}

const fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

const fn build_zobrist() -> Zobrist {
    let mut st = 0x1234_5678_9ABC_DEF0;
    let mut z = Zobrist { pieces: [[0; 64]; 12], black_to_move: 0, castling: [0; 16], ep_file: [0; 8] };
    let mut i = 0;
    while i < 12 {
        let mut j = 0;
        while j < 64 {
            z.pieces[i][j] = splitmix64(&mut st);
            j += 1;
        }
        i += 1;
    }
    z.black_to_move = splitmix64(&mut st);
    let mut i = 0;
    while i < 16 {
        z.castling[i] = splitmix64(&mut st);
        i += 1;
    }
    let mut i = 0;
    while i < 8 {
        z.ep_file[i] = splitmix64(&mut st);
        i += 1;
    }
    z
}

static ZOBRIST: Zobrist = build_zobrist();

#[cfg(test)]
mod tests {
    use super::*;

    fn perft(pos: &Position, depth: u32) -> u64 {
        if depth == 0 {
            return 1;
        }
        pos.legal_moves().into_iter().map(|m| perft(&pos.make_move(m), depth - 1)).sum()
    }

    #[test]
    fn perft_start() {
        assert_eq!(perft(&Position::start(), 4), 197_281);
    }

    #[test]
    fn perft_kiwipete() {
        let p = Position::from_fen("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1").unwrap();
        assert_eq!(perft(&p, 3), 97_862);
    }

    #[test]
    fn perft_endgame() {
        let p = Position::from_fen("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1").unwrap();
        assert_eq!(perft(&p, 5), 674_624);
    }

    #[test]
    fn perft_promotions() {
        let p = Position::from_fen("r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1").unwrap();
        assert_eq!(perft(&p, 3), 9_467);
    }

    #[test]
    fn fen_round_trip() {
        for fen in [START_FEN, "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1"] {
            assert_eq!(Position::from_fen(fen).unwrap().to_fen(), fen);
        }
    }

    #[test]
    fn attackers_found() {
        // e4 pawn attacked by d5 pawn and f6 knight, defended by nothing.
        let p = Position::from_fen("4k3/8/5n2/3p4/4P3/8/8/4K3 w - - 0 1").unwrap();
        let mut a = p.attackers(parse_square("e4").unwrap(), Color::Black);
        a.sort();
        assert_eq!(a, vec![parse_square("d5").unwrap(), parse_square("f6").unwrap()]);
    }

    #[test]
    fn san_basics() {
        let p = Position::start();
        assert_eq!(p.san(Move::new(12, 28)), "e4");
        assert_eq!(p.san(Move::new(6, 21)), "Nf3");
    }
}
