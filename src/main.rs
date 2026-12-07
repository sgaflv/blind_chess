mod board;
mod engine;
mod game;
mod render;

use board::{Color as Side, Kind, Move, Piece, Square, file_of, rank_of, square};
use game::Game;
use macroquad::prelude::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

const SQ: f32 = 80.0;
const BOARD_X: f32 = 24.0;
const BOARD_Y: f32 = 24.0;
const PANEL_X: f32 = BOARD_X + 8.0 * SQ + 28.0;
const PANEL_W: f32 = 220.0;

const LIGHT: Color = Color::new(0.94, 0.85, 0.71, 1.0);
const DARK: Color = Color::new(0.71, 0.53, 0.39, 1.0);
const BG: Color = Color::new(0.16, 0.17, 0.19, 1.0);
const TEXT: Color = Color::new(0.92, 0.92, 0.92, 1.0);
const DIM_TEXT: Color = Color::new(0.65, 0.66, 0.70, 1.0);

const PROMO_CHOICES: [Kind; 4] = [Kind::Queen, Kind::Rook, Kind::Bishop, Kind::Knight];

fn window_conf() -> Conf {
    Conf {
        window_title: "Blind Chess".to_owned(),
        window_width: (PANEL_X + PANEL_W + 24.0) as i32,
        window_height: (BOARD_Y * 2.0 + 8.0 * SQ) as i32,
        window_resizable: false,
        ..Default::default()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Level {
    Easy,
    Medium,
    Hard,
}

impl Level {
    fn name(self) -> &'static str {
        match self {
            Level::Easy => "Easy",
            Level::Medium => "Medium",
            Level::Hard => "Hard",
        }
    }

    fn next(self) -> Level {
        match self {
            Level::Easy => Level::Medium,
            Level::Medium => Level::Hard,
            Level::Hard => Level::Easy,
        }
    }

    fn limits(self) -> engine::Limits {
        let (max_depth, ms) = match self {
            Level::Easy => (2, 500),
            Level::Medium => (4, 1000),
            Level::Hard => (64, 2000),
        };
        engine::Limits { max_depth, max_time: Duration::from_millis(ms) }
    }
}

#[derive(Clone, Copy)]
enum Action {
    NewAsWhite,
    NewAsBlack,
    Undo,
    CycleLevel,
    Flip,
}

struct EngineJob {
    rx: Receiver<Option<Move>>,
    stop: Arc<AtomicBool>,
}

struct App {
    game: Game,
    human: Side,
    flipped: bool,
    level: Level,
    selected: Option<Square>,
    dragging: bool,
    promotion: Option<(Square, Square)>,
    job: Option<EngineJob>,
}

impl App {
    fn new() -> Self {
        App {
            game: Game::new(),
            human: Side::White,
            flipped: false,
            level: Level::Medium,
            selected: None,
            dragging: false,
            promotion: None,
            job: None,
        }
    }

    // ---- coordinates -------------------------------------------------------

    fn square_origin(&self, s: Square) -> (f32, f32) {
        let (f, r) = (file_of(s), rank_of(s));
        let (col, row) = if self.flipped { (7 - f, r) } else { (f, 7 - r) };
        (BOARD_X + col as f32 * SQ, BOARD_Y + row as f32 * SQ)
    }

    fn square_at(&self, x: f32, y: f32) -> Option<Square> {
        let col = ((x - BOARD_X) / SQ).floor() as i32;
        let row = ((y - BOARD_Y) / SQ).floor() as i32;
        if !(0..8).contains(&col) || !(0..8).contains(&row) {
            return None;
        }
        if self.flipped { square(7 - col, row) } else { square(col, 7 - row) }
    }

    fn buttons(&self) -> Vec<(Action, Rect, String)> {
        let labels = [
            (Action::NewAsWhite, "New game as White".to_owned()),
            (Action::NewAsBlack, "New game as Black".to_owned()),
            (Action::Undo, "Undo move".to_owned()),
            (Action::CycleLevel, format!("Level: {}", self.level.name())),
            (Action::Flip, "Flip board".to_owned()),
        ];
        labels
            .into_iter()
            .enumerate()
            .map(|(i, (a, l))| (a, Rect::new(PANEL_X, 130.0 + i as f32 * 46.0, PANEL_W, 36.0), l))
            .collect()
    }

    fn promo_rects(&self) -> Vec<(Kind, Rect)> {
        let total = 4.0 * SQ + 3.0 * 8.0;
        let x0 = BOARD_X + 4.0 * SQ - total / 2.0;
        let y0 = BOARD_Y + 4.0 * SQ - SQ / 2.0;
        PROMO_CHOICES.iter().enumerate().map(|(i, &k)| (k, Rect::new(x0 + i as f32 * (SQ + 8.0), y0, SQ, SQ))).collect()
    }

    // ---- game flow ---------------------------------------------------------

    fn thinking(&self) -> bool {
        self.job.is_some()
    }

    fn human_to_move(&self) -> bool {
        self.game.pos.side == self.human && self.game.outcome().is_none()
    }

    fn cancel_engine(&mut self) {
        if let Some(job) = self.job.take() {
            job.stop.store(true, Ordering::Relaxed);
        }
    }

    fn reset_selection(&mut self) {
        self.selected = None;
        self.dragging = false;
        self.promotion = None;
    }

    fn new_game(&mut self, human: Side) {
        self.cancel_engine();
        self.reset_selection();
        self.game = Game::new();
        self.human = human;
        self.flipped = human == Side::Black;
    }

    fn undo(&mut self) {
        self.cancel_engine();
        self.reset_selection();
        // Step back to the previous position where it is the human's turn.
        if !self.game.undo() {
            return;
        }
        while self.game.pos.side != self.human && self.game.undo() {}
    }

    fn start_engine_if_needed(&mut self) {
        if self.job.is_some() || self.game.pos.side == self.human || self.game.outcome().is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let pos = self.game.pos;
        let history = self.game.hashes().to_vec();
        let limits = self.level.limits();
        let thread_stop = stop.clone();
        std::thread::spawn(move || {
            let mv = engine::best_move(&pos, &history, limits, &thread_stop);
            let _ = tx.send(mv);
        });
        self.job = Some(EngineJob { rx, stop });
    }

    fn poll_engine(&mut self) {
        let Some(job) = &self.job else { return };
        match job.rx.try_recv() {
            Ok(mv) => {
                self.job = None;
                if let Some(mv) = mv {
                    self.game.play(mv);
                }
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => self.job = None,
        }
    }

    fn targets(&self, from: Square) -> Vec<Move> {
        self.game.pos.legal_moves().into_iter().filter(|m| m.from == from).collect()
    }

    fn try_move(&mut self, from: Square, to: Square) -> bool {
        let candidates: Vec<Move> = self.targets(from).into_iter().filter(|m| m.to == to).collect();
        match candidates.len() {
            0 => false,
            1 => {
                self.game.play(candidates[0]);
                self.reset_selection();
                true
            }
            _ => {
                // Several moves to one square means a promotion: ask which piece.
                self.promotion = Some((from, to));
                self.selected = None;
                self.dragging = false;
                true
            }
        }
    }

    // ---- input -------------------------------------------------------------

    fn handle_input(&mut self) {
        let (mx, my) = mouse_position();
        let pressed = is_mouse_button_pressed(MouseButton::Left);
        let released = is_mouse_button_released(MouseButton::Left);

        if pressed {
            for (action, rect, _) in self.buttons() {
                if rect.contains(vec2(mx, my)) {
                    match action {
                        Action::NewAsWhite => self.new_game(Side::White),
                        Action::NewAsBlack => self.new_game(Side::Black),
                        Action::Undo => self.undo(),
                        Action::CycleLevel => self.level = self.level.next(),
                        Action::Flip => self.flipped = !self.flipped,
                    }
                    return;
                }
            }
        }

        if let Some((from, to)) = self.promotion {
            if pressed {
                let choice = self.promo_rects().into_iter().find(|(_, r)| r.contains(vec2(mx, my)));
                if let Some((kind, _)) = choice {
                    self.game.play(Move { from, to, promo: Some(kind) });
                }
                self.promotion = None;
            }
            return;
        }

        if !self.human_to_move() {
            self.selected = None;
            self.dragging = false;
            return;
        }

        let hovered = self.square_at(mx, my);
        if pressed {
            let Some(s) = hovered else {
                self.selected = None;
                return;
            };
            if let Some(sel) = self.selected
                && sel != s
                && self.try_move(sel, s)
            {
                return;
            }
            if self.game.pos.board[s].is_some_and(|p| p.color == self.human) {
                self.selected = Some(s);
                self.dragging = true;
            } else {
                self.selected = None;
            }
        }
        if released && self.dragging {
            self.dragging = false;
            if let (Some(sel), Some(s)) = (self.selected, hovered)
                && sel != s
            {
                self.try_move(sel, s);
            }
        }
    }

    // ---- drawing -----------------------------------------------------------

    fn draw(&self) {
        clear_background(BG);
        self.draw_board();
        self.draw_panel();
        if self.promotion.is_some() {
            self.draw_promotion();
        }
    }

    fn draw_board(&self) {
        let pos = &self.game.pos;
        let last = self.game.last_move();
        let check_sq = pos.king_square(pos.side).filter(|_| pos.in_check(pos.side));
        let (mx, my) = mouse_position();

        for s in 0..64 {
            let (x, y) = self.square_origin(s);
            let light = (file_of(s) + rank_of(s)) % 2 == 1;
            draw_rectangle(x, y, SQ, SQ, if light { LIGHT } else { DARK });
            if last.is_some_and(|m| m.from == s || m.to == s) {
                draw_rectangle(x, y, SQ, SQ, Color::new(0.85, 0.80, 0.20, 0.45));
            }
            if self.selected == Some(s) {
                draw_rectangle(x, y, SQ, SQ, Color::new(0.30, 0.65, 0.30, 0.55));
            }
            if check_sq == Some(s) {
                draw_circle(x + SQ / 2.0, y + SQ / 2.0, SQ * 0.48, Color::new(0.90, 0.10, 0.10, 0.55));
            }
        }

        // Coordinates along the left and bottom edges.
        for i in 0..8 {
            let (file, rank) = if self.flipped { (7 - i, i) } else { (i, 7 - i) };
            let label_color = |light: bool| if light { DARK } else { LIGHT };
            let rank_char = ((b'1' + rank as u8) as char).to_string();
            let (_, ry) = self.square_origin(square(0, rank).unwrap());
            let rank_light = (rank + if self.flipped { 7 } else { 0 }) % 2 == 1;
            draw_text(&rank_char, BOARD_X + 3.0, ry + 15.0, 18.0, label_color(rank_light));
            let file_char = ((b'a' + file as u8) as char).to_string();
            let (fx, _) = self.square_origin(square(file, 0).unwrap());
            let file_light = (file + if self.flipped { 7 } else { 0 }) % 2 == 1;
            draw_text(&file_char, fx + SQ - 12.0, BOARD_Y + 8.0 * SQ - 5.0, 18.0, label_color(file_light));
        }

        let dragged = if self.dragging { self.selected } else { None };
        for s in 0..64 {
            if let Some(p) = pos.board[s]
                && dragged != Some(s)
            {
                let (x, y) = self.square_origin(s);
                render::draw_piece(p, x, y, SQ);
            }
        }

        if let Some(sel) = self.selected {
            for m in self.targets(sel) {
                let (x, y) = self.square_origin(m.to);
                let (cx, cy) = (x + SQ / 2.0, y + SQ / 2.0);
                let hint = Color::new(0.10, 0.10, 0.10, 0.30);
                if pos.board[m.to].is_some() {
                    draw_circle_lines(cx, cy, SQ * 0.45, 6.0, hint);
                } else {
                    draw_circle(cx, cy, SQ * 0.15, hint);
                }
            }
        }

        if let Some(s) = dragged
            && let Some(p) = pos.board[s]
        {
            render::draw_piece(p, mx - SQ / 2.0, my - SQ / 2.0, SQ);
        }

        draw_rectangle_lines(BOARD_X - 2.0, BOARD_Y - 2.0, 8.0 * SQ + 4.0, 8.0 * SQ + 4.0, 2.0, Color::new(0.0, 0.0, 0.0, 0.6));
    }

    fn draw_panel(&self) {
        draw_text("Blind Chess", PANEL_X, BOARD_Y + 30.0, 36.0, TEXT);

        let status = match self.game.outcome() {
            Some(o) => o.describe(),
            None if self.thinking() => "Computer is thinking...".to_owned(),
            None if self.game.pos.side == self.human => format!("Your move ({})", self.human.name()),
            None => "Computer to move".to_owned(),
        };
        draw_text(&status, PANEL_X, BOARD_Y + 66.0, 22.0, TEXT);
        if self.game.outcome().is_none() && self.game.pos.in_check(self.game.pos.side) {
            draw_text("Check!", PANEL_X, BOARD_Y + 90.0, 22.0, Color::new(1.0, 0.45, 0.4, 1.0));
        }

        let (mx, my) = mouse_position();
        for (_, rect, label) in self.buttons() {
            let hover = rect.contains(vec2(mx, my));
            let fill = if hover { Color::new(0.33, 0.36, 0.42, 1.0) } else { Color::new(0.25, 0.27, 0.31, 1.0) };
            draw_rectangle(rect.x, rect.y, rect.w, rect.h, fill);
            draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 1.0, Color::new(0.45, 0.47, 0.52, 1.0));
            let dims = measure_text(&label, None, 20, 1.0);
            draw_text(&label, rect.x + (rect.w - dims.width) / 2.0, rect.y + rect.h / 2.0 + 6.0, 20.0, TEXT);
        }

        // Move list, scrolled so the latest moves are visible.
        let top = 130.0 + 5.0 * 46.0 + 20.0;
        draw_text("Moves", PANEL_X, top, 22.0, DIM_TEXT);
        let line_h = 20.0;
        let max_lines = ((BOARD_Y + 8.0 * SQ - top - 10.0) / line_h) as usize;
        let lines: Vec<String> = self
            .game
            .moves
            .chunks(2)
            .enumerate()
            .map(|(i, pair)| {
                let black = pair.get(1).map_or("", |p| p.san.as_str());
                format!("{:>3}. {:<8} {}", i + 1, pair[0].san, black)
            })
            .collect();
        let skip = lines.len().saturating_sub(max_lines);
        for (i, line) in lines.iter().skip(skip).enumerate() {
            draw_text(line, PANEL_X, top + 24.0 + i as f32 * line_h, 20.0, TEXT);
        }
    }

    fn draw_promotion(&self) {
        draw_rectangle(BOARD_X, BOARD_Y, 8.0 * SQ, 8.0 * SQ, Color::new(0.0, 0.0, 0.0, 0.5));
        let (mx, my) = mouse_position();
        for (kind, r) in self.promo_rects() {
            let hover = r.contains(vec2(mx, my));
            draw_rectangle(r.x, r.y, r.w, r.h, if hover { LIGHT } else { Color::new(0.85, 0.85, 0.85, 1.0) });
            draw_rectangle_lines(r.x, r.y, r.w, r.h, 2.0, BLACK);
            render::draw_piece(Piece::new(self.human, kind), r.x, r.y, SQ);
        }
        let msg = "Choose promotion piece";
        let dims = measure_text(msg, None, 24, 1.0);
        draw_text(msg, BOARD_X + 4.0 * SQ - dims.width / 2.0, BOARD_Y + 3.5 * SQ - 16.0, 24.0, WHITE);
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let mut app = App::new();
    loop {
        app.poll_engine();
        app.handle_input();
        app.start_engine_if_needed();
        app.draw();
        next_frame().await;
    }
}
