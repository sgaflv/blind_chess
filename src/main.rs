mod board;
mod coach;
mod engine;
mod game;
mod mcp;
mod render;

use board::{Color as Side, Kind, Move, Piece, Position, Square, file_of, rank_of, square, square_name};
use coach::{Comment, Summary, Tone, TurnReply, TurnRequest};
use engine::{MAX_LEVEL, MIN_LEVEL, Rng};
use game::{Game, Outcome};
use macroquad::prelude::*;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

const SQ: f32 = 80.0;
const BOARD_X: f32 = 24.0;
const BOARD_Y: f32 = 24.0;
const BOARD_BOTTOM: f32 = BOARD_Y + 8.0 * SQ;
const PANEL_X: f32 = BOARD_X + 8.0 * SQ + 28.0;
const PANEL_W: f32 = 340.0;

const LIGHT: Color = Color::new(0.94, 0.85, 0.71, 1.0);
const DARK: Color = Color::new(0.71, 0.53, 0.39, 1.0);
const BG: Color = Color::new(0.16, 0.17, 0.19, 1.0);
const TEXT: Color = Color::new(0.92, 0.92, 0.92, 1.0);
const DIM_TEXT: Color = Color::new(0.65, 0.66, 0.70, 1.0);
const HINT: Color = Color::new(0.20, 0.45, 0.95, 0.65);

/// The computer always waits at least this long before showing its reply.
const MIN_THINK: Duration = Duration::from_secs(1);
const DEFAULT_LEVEL: u8 = 3;
const PROMO_CHOICES: [Kind; 4] = [Kind::Queen, Kind::Rook, Kind::Bishop, Kind::Knight];

/// DejaVu Sans: covers Latin, Cyrillic and Greek, so the AI coach can talk
/// in e.g. Russian. License: assets/DejaVuSans-LICENSE.txt.
const FONT_BYTES: &[u8] = include_bytes!("../assets/DejaVuSans.ttf");

thread_local! {
    static FONT: RefCell<Option<Font>> = const { RefCell::new(None) };
}

fn font() -> Option<Font> {
    FONT.with(|f| f.borrow().clone())
}

fn draw_label(text: &str, x: f32, y: f32, size: f32, color: Color) {
    let font = font();
    draw_text_ex(text, x, y, TextParams { font: font.as_ref(), font_size: size as u16, color, ..Default::default() });
}

fn window_conf() -> Conf {
    Conf {
        window_title: "Blind Chess".to_owned(),
        window_width: (PANEL_X + PANEL_W + 24.0) as i32,
        window_height: (BOARD_BOTTOM + BOARD_Y) as i32,
        window_resizable: false,
        ..Default::default()
    }
}

fn level_description(level: u8) -> &'static str {
    match level {
        1..=2 => "beginner",
        3..=4 => "easy",
        5..=6 => "medium",
        7..=8 => "hard",
        _ => "expert",
    }
}

#[derive(Clone, Copy)]
enum Action {
    NewAsWhite,
    NewAsBlack,
    Undo,
    Hint,
    Flip,
    ToggleCoach,
    LevelDown,
    LevelUp,
}

/// The computer's turn, computed on a background thread.
struct TurnJob {
    rx: Receiver<TurnReply>,
    stop: Arc<AtomicBool>,
    started: Instant,
    ready: Option<TurnReply>,
    expects_reply: bool,
}

struct Hint {
    hash: u64,
    mv: Move,
    /// 1 = point at the piece, 2 = show the whole move.
    stage: u8,
}

struct App {
    game: Game,
    human: Side,
    flipped: bool,
    level: u8,
    coach_on: bool,
    selected: Option<Square>,
    dragging: bool,
    promotion: Option<(Square, Square)>,
    job: Option<TurnJob>,
    comments: Vec<Comment>,
    hint: Option<Hint>,
    last_summary: Summary,
    announced_end: bool,
    rng: Rng,
    bridge: Option<Arc<mcp::Bridge>>,
    dirty: bool,
}

impl App {
    fn new(bridge: Option<Arc<mcp::Bridge>>) -> Self {
        let mut app = App {
            game: Game::new(),
            human: Side::White,
            flipped: false,
            level: DEFAULT_LEVEL,
            coach_on: true,
            selected: None,
            dragging: false,
            promotion: None,
            job: None,
            comments: Vec::new(),
            hint: None,
            last_summary: Summary::default(),
            announced_end: false,
            rng: Rng::from_time(),
            bridge,
            dirty: true,
        };
        app.new_game(Side::White);
        app
    }

    // ---- coordinates -------------------------------------------------------

    fn square_origin(&self, s: Square) -> (f32, f32) {
        let (f, r) = (file_of(s), rank_of(s));
        let (col, row) = if self.flipped { (7 - f, r) } else { (f, 7 - r) };
        (BOARD_X + col as f32 * SQ, BOARD_Y + row as f32 * SQ)
    }

    fn square_center(&self, s: Square) -> Vec2 {
        let (x, y) = self.square_origin(s);
        vec2(x + SQ / 2.0, y + SQ / 2.0)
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
        let (y0, h, row, gap) = (124.0, 38.0, 46.0, 8.0);
        let half = (PANEL_W - gap) / 2.0;
        let left = |r: f32| Rect::new(PANEL_X, y0 + r * row, half, h);
        let right = |r: f32| Rect::new(PANEL_X + half + gap, y0 + r * row, half, h);
        vec![
            (Action::NewAsWhite, left(0.0), "Play as White".to_owned()),
            (Action::NewAsBlack, right(0.0), "Play as Black".to_owned()),
            (Action::Undo, left(1.0), "Undo".to_owned()),
            (Action::Hint, right(1.0), "Hint".to_owned()),
            (Action::Flip, left(2.0), "Flip board".to_owned()),
            (Action::ToggleCoach, right(2.0), format!("Coach: {}", if self.coach_on { "on" } else { "off" })),
            (Action::LevelDown, Rect::new(PANEL_X, y0 + 3.0 * row, 44.0, h), "-".to_owned()),
            (Action::LevelUp, Rect::new(PANEL_X + PANEL_W - 44.0, y0 + 3.0 * row, 44.0, h), "+".to_owned()),
        ]
    }

    fn promo_rects(&self) -> Vec<(Kind, Rect)> {
        let total = 4.0 * SQ + 3.0 * 8.0;
        let x0 = BOARD_X + 4.0 * SQ - total / 2.0;
        let y0 = BOARD_Y + 4.0 * SQ - SQ / 2.0;
        PROMO_CHOICES.iter().enumerate().map(|(i, &k)| (k, Rect::new(x0 + i as f32 * (SQ + 8.0), y0, SQ, SQ))).collect()
    }

    // ---- game flow ---------------------------------------------------------

    fn say(&mut self, tone: Tone, text: impl Into<String>) {
        self.comments.push(Comment::new(tone, text));
        if self.comments.len() > 100 {
            self.comments.remove(0);
        }
        self.dirty = true;
    }

    fn computer_thinking(&self) -> bool {
        self.job.as_ref().is_some_and(|j| j.expects_reply)
    }

    fn human_to_move(&self) -> bool {
        self.job.is_none() && self.game.pos.side == self.human && self.game.outcome().is_none()
    }

    fn cancel_job(&mut self) {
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
        self.cancel_job();
        self.reset_selection();
        self.game = Game::new();
        self.human = human;
        self.flipped = human == Side::Black;
        self.hint = None;
        self.last_summary = Summary::default();
        self.announced_end = false;
        self.comments.clear();
        self.say(
            Tone::Info,
            format!(
                "New game! You play {}, I'm at level {} ({}). Click or drag a piece to move. Stuck? Press Hint.",
                human.name(),
                self.level,
                level_description(self.level)
            ),
        );
        self.push_event(json!({"type": "new_game", "player_color": human.name(), "level": self.level}));
    }

    fn undo(&mut self) {
        self.cancel_job();
        self.reset_selection();
        // Step back to the previous position where it is the human's turn.
        if !self.game.undo() {
            return;
        }
        while self.game.pos.side != self.human && self.game.undo() {}
        self.announced_end = false;
        self.hint = None;
        self.say(Tone::Info, "Move taken back. Have another look!");
        self.push_event(json!({"type": "undo", "state": self.snapshot()}));
    }

    fn play_human(&mut self, mv: Move) {
        let before = self.game.pos;
        self.game.play(mv);
        self.reset_selection();
        self.hint = None;
        self.dirty = true;
        self.start_turn(Some((before, mv)));
    }

    /// Hands the turn to the background thread: judge the player's move (if
    /// any) and, unless the game is over, pick the computer's reply.
    fn start_turn(&mut self, human_move: Option<(Position, Move)>) {
        let game_over = self.game.outcome().is_some();
        let req = TurnRequest {
            human: self.human,
            level: self.level,
            human_move,
            pos: self.game.pos,
            history: self.game.hashes().to_vec(),
            game_over,
            already_warned: self.last_summary.warned.clone(),
            seed: self.rng.next_u64(),
        };
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = stop.clone();
        std::thread::spawn(move || {
            let _ = tx.send(coach::run_turn(req, &thread_stop));
        });
        self.job = Some(TurnJob { rx, stop, started: Instant::now(), ready: None, expects_reply: !game_over });
    }

    fn poll_turn(&mut self) {
        let Some(job) = &mut self.job else { return };
        if job.ready.is_none() {
            match job.rx.try_recv() {
                Ok(reply) => job.ready = Some(reply),
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    self.job = None;
                    return;
                }
            }
        }
        if job.expects_reply && job.started.elapsed() < MIN_THINK {
            return;
        }
        let reply = self.job.take().and_then(|j| j.ready).expect("reply is ready");
        if let Some(m) = reply.reply {
            self.game.play(m);
        }
        for c in &reply.comments {
            let is_coach = c.tone != Tone::Computer;
            // Skip coach lines said recently, so tips don't repeat every turn.
            let repeated = self.comments.iter().rev().take(12).any(|old| old.text == c.text);
            if !is_coach || (self.coach_on && !repeated) {
                self.say(c.tone, c.text.clone());
            }
        }
        let s = &reply.summary;
        if s.human_move.is_some() || s.computer_move.is_some() {
            self.push_event(json!({
                "type": "turn",
                "player_move": s.human_move,
                "player_move_quality": s.quality,
                "engine_best_move_was": s.best_move,
                "centipawns_lost": s.loss_cp,
                "computer_reply": s.computer_move,
                "player_pieces_under_attack": s.threatened,
                "engine_suggestion_for_player": s.suggestion,
                "evaluation_cp_for_player": s.eval_cp,
                "builtin_coach_said": reply.comments.iter().map(|c| c.text.clone()).collect::<Vec<_>>(),
                "state": self.snapshot(),
            }));
        }
        self.last_summary = reply.summary;
        self.check_game_over();
        self.dirty = true;
    }

    fn check_game_over(&mut self) {
        let Some(outcome) = self.game.outcome() else { return };
        if self.announced_end {
            return;
        }
        self.announced_end = true;
        let text = match outcome {
            Outcome::Checkmate { winner } if winner == self.human => {
                "Checkmate! You won - congratulations! Try a higher level next time?".to_owned()
            }
            Outcome::Checkmate { .. } => {
                "Checkmate. I won this time - but you can press Undo, or try a lower level. Want a rematch?".to_owned()
            }
            draw => format!("{}. Well played!", draw.describe()),
        };
        self.say(Tone::Result, text);
        self.push_event(json!({"type": "game_over", "result": outcome.describe(), "state": self.snapshot()}));
    }

    fn show_hint(&mut self) {
        if !self.human_to_move() {
            return;
        }
        let hash = self.game.pos.hash();
        if let Some(h) = &mut self.hint
            && h.hash == hash
        {
            h.stage = 2;
            let san = self.game.pos.san(h.mv);
            self.say(Tone::Tip, format!("Hint: try {san}."));
            return;
        }
        let stop = AtomicBool::new(false);
        let scored = engine::analyze(&self.game.pos, self.game.hashes(), 4, Duration::from_millis(400), &stop);
        if let Some(&(mv, _)) = scored.first() {
            let kind = self.game.pos.board[mv.from].map_or("piece", |p| p.kind.name());
            self.hint = Some(Hint { hash, mv, stage: 1 });
            self.say(Tone::Tip, format!("Hint: look at your {kind} on {}. (Press Hint again to see the move.)", square_name(mv.from)));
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
                self.play_human(candidates[0]);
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

    // ---- MCP bridge --------------------------------------------------------

    fn status_text(&self) -> String {
        match self.game.outcome() {
            Some(o) => o.describe(),
            None if self.computer_thinking() => "Computer is thinking...".to_owned(),
            None if self.game.pos.side == self.human => format!("Your move ({})", self.human.name()),
            None => "Computer to move".to_owned(),
        }
    }

    fn move_text(&self) -> String {
        self.game
            .moves
            .chunks(2)
            .enumerate()
            .map(|(i, pair)| {
                let black = pair.get(1).map_or(String::new(), |p| format!(" {}", p.san));
                format!("{}.{}{}", i + 1, pair[0].san, black)
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn snapshot(&self) -> Value {
        let s = &self.last_summary;
        let recent: Vec<Value> = self
            .comments
            .iter()
            .rev()
            .take(8)
            .rev()
            .map(|c| json!({"from": format!("{:?}", c.tone), "text": c.text}))
            .collect();
        json!({
            "fen": self.game.pos.to_fen(),
            "board": self.game.pos.ascii(),
            "player_color": self.human.name(),
            "side_to_move": self.game.pos.side.name(),
            "players_turn": self.game.pos.side == self.human && self.game.outcome().is_none(),
            "status": self.status_text(),
            "level": self.level,
            "moves": self.move_text(),
            "engine_suggestion_for_player": s.suggestion,
            "evaluation_cp_for_player": s.eval_cp,
            "player_pieces_under_attack": s.threatened,
            "builtin_coach_enabled": self.coach_on,
            "recent_comments": recent,
        })
    }

    fn push_event(&self, event: Value) {
        if let Some(b) = &self.bridge {
            b.push_event(event);
        }
    }

    fn sync_bridge(&mut self) {
        let Some(bridge) = self.bridge.clone() else { return };
        for msg in bridge.take_inbox() {
            match msg {
                mcp::Inbox::Say(text) => self.say(Tone::Agent, displayable(&text)),
                mcp::Inbox::BuiltinCoach(on) => {
                    self.coach_on = on;
                    self.say(Tone::Info, format!("Built-in coach turned {} by the AI coach.", if on { "on" } else { "off" }));
                }
            }
        }
        if self.dirty {
            self.dirty = false;
            bridge.set_snapshot(self.snapshot());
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
                        Action::Hint => self.show_hint(),
                        Action::Flip => self.flipped = !self.flipped,
                        Action::ToggleCoach => self.coach_on = !self.coach_on,
                        Action::LevelDown => self.level = (self.level - 1).max(MIN_LEVEL),
                        Action::LevelUp => self.level = (self.level + 1).min(MAX_LEVEL),
                    }
                    self.dirty = true;
                    return;
                }
            }
        }

        if let Some((from, to)) = self.promotion {
            if pressed {
                let choice = self.promo_rects().into_iter().find(|(_, r)| r.contains(vec2(mx, my)));
                self.promotion = None;
                if let Some((kind, _)) = choice {
                    self.play_human(Move { from, to, promo: Some(kind) });
                }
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
        let hint = self.hint.as_ref().filter(|h| h.hash == pos.hash());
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
            if hint.is_some_and(|h| h.mv.from == s) {
                draw_rectangle_lines(x + 2.0, y + 2.0, SQ - 4.0, SQ - 4.0, 5.0, HINT);
            }
            if check_sq == Some(s) {
                draw_circle(x + SQ / 2.0, y + SQ / 2.0, SQ * 0.48, Color::new(0.90, 0.10, 0.10, 0.55));
            }
        }

        // Coordinates along the left and bottom edges.
        for i in 0..8 {
            let (file, rank) = if self.flipped { (7 - i, i) } else { (i, 7 - i) };
            let label_color = |light: bool| if light { DARK } else { LIGHT };
            let edge = if self.flipped { 7 } else { 0 };
            let (_, ry) = self.square_origin(square(0, rank).unwrap());
            let rank_label = ((b'1' + rank as u8) as char).to_string();
            draw_label(&rank_label, BOARD_X + 3.0, ry + 15.0, 18.0, label_color((rank + edge) % 2 == 1));
            let (fx, _) = self.square_origin(square(file, 0).unwrap());
            let file_label = ((b'a' + file as u8) as char).to_string();
            draw_label(&file_label, fx + SQ - 12.0, BOARD_BOTTOM - 5.0, 18.0, label_color((file + edge) % 2 == 1));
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

        if let Some(h) = hint.filter(|h| h.stage >= 2) {
            draw_arrow(self.square_center(h.mv.from), self.square_center(h.mv.to), HINT);
        }

        if let Some(sel) = self.selected {
            for m in self.targets(sel) {
                let c = self.square_center(m.to);
                let mark = Color::new(0.10, 0.10, 0.10, 0.30);
                if pos.board[m.to].is_some() {
                    draw_circle_lines(c.x, c.y, SQ * 0.45, 6.0, mark);
                } else {
                    draw_circle(c.x, c.y, SQ * 0.15, mark);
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
        draw_label("Blind Chess", PANEL_X, BOARD_Y + 30.0, 36.0, TEXT);
        draw_label(&self.status_text(), PANEL_X, BOARD_Y + 62.0, 22.0, TEXT);
        if self.game.outcome().is_none() && self.game.pos.in_check(self.game.pos.side) {
            draw_label("Check!", PANEL_X, BOARD_Y + 86.0, 22.0, Color::new(1.0, 0.45, 0.4, 1.0));
        }

        let (mx, my) = mouse_position();
        let buttons = self.buttons();
        for (_, rect, label) in &buttons {
            let hover = rect.contains(vec2(mx, my));
            let fill = if hover { Color::new(0.33, 0.36, 0.42, 1.0) } else { Color::new(0.25, 0.27, 0.31, 1.0) };
            draw_rectangle(rect.x, rect.y, rect.w, rect.h, fill);
            draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 1.0, Color::new(0.45, 0.47, 0.52, 1.0));
            let size = if label.len() == 1 { 28 } else { 17 };
            let dims = measure_text(label, font().as_ref(), size, 1.0);
            draw_label(label, rect.x + (rect.w - dims.width) / 2.0, rect.y + rect.h / 2.0 + dims.height / 2.0, size as f32, TEXT);
        }
        let level_row = buttons.last().unwrap().1;
        let level = format!("Level {} of 10 ({})", self.level, level_description(self.level));
        let dims = measure_text(&level, font().as_ref(), 20, 1.0);
        draw_label(&level, PANEL_X + (PANEL_W - dims.width) / 2.0, level_row.y + 25.0, 20.0, TEXT);

        // Coach messages, newest at the bottom.
        let (box_top, box_bottom) = (level_row.y + level_row.h + 12.0, BOARD_BOTTOM - 112.0);
        draw_rectangle(PANEL_X, box_top, PANEL_W, box_bottom - box_top, Color::new(0.11, 0.12, 0.13, 1.0));
        draw_label("Coach", PANEL_X + 10.0, box_top + 22.0, 20.0, DIM_TEXT);
        if self.bridge.as_ref().is_some_and(|b| b.agent_connected()) {
            draw_label("AI coach connected", PANEL_X + 80.0, box_top + 22.0, 18.0, tone_color(Tone::Agent));
        }
        let line_h = 20.0;
        let mut lines: Vec<(String, Color, bool)> = Vec::new();
        for c in self.comments.iter().rev().take(30).rev() {
            let text = if c.tone == Tone::Agent { format!("Coach: {}", c.text) } else { c.text.clone() };
            for (i, line) in wrap(&text, PANEL_W - 20.0, 18).into_iter().enumerate() {
                lines.push((line, tone_color(c.tone), i == 0));
            }
        }
        let max_lines = ((box_bottom - box_top - 40.0) / line_h) as usize;
        let mut y = box_top + 46.0;
        for (i, (line, color, first)) in lines.iter().skip(lines.len().saturating_sub(max_lines)).enumerate() {
            if *first && i > 0 {
                y += 3.0;
            }
            draw_label(line, PANEL_X + 10.0, y, 18.0, *color);
            y += line_h;
        }

        // Move list, scrolled so the latest moves are visible.
        draw_label("Moves", PANEL_X, box_bottom + 24.0, 20.0, DIM_TEXT);
        let move_lines = wrap(&self.move_text(), PANEL_W, 18);
        for (i, line) in move_lines.iter().skip(move_lines.len().saturating_sub(4)).enumerate() {
            draw_label(line, PANEL_X, box_bottom + 46.0 + i as f32 * 20.0, 18.0, TEXT);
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
        let dims = measure_text(msg, font().as_ref(), 24, 1.0);
        draw_label(msg, BOARD_X + 4.0 * SQ - dims.width / 2.0, BOARD_Y + 3.5 * SQ - 16.0, 24.0, WHITE);
    }
}

fn tone_color(tone: Tone) -> Color {
    match tone {
        Tone::Praise => Color::new(0.55, 0.85, 0.55, 1.0),
        Tone::Info => TEXT,
        Tone::Warning => Color::new(1.0, 0.65, 0.35, 1.0),
        Tone::Tip => Color::new(0.95, 0.85, 0.45, 1.0),
        Tone::Computer => Color::new(0.68, 0.73, 0.85, 1.0),
        Tone::Agent => Color::new(0.45, 0.85, 0.95, 1.0),
        Tone::Result => WHITE,
    }
}

fn draw_arrow(from: Vec2, to: Vec2, color: Color) {
    let dir = (to - from).normalize_or_zero();
    let side = vec2(-dir.y, dir.x);
    let base = to - dir * 26.0;
    draw_line(from.x, from.y, base.x, base.y, 12.0, color);
    draw_triangle(to, base + side * 20.0, base - side * 20.0, color);
}

/// Word-wraps `text` to lines no wider than `width` pixels.
fn wrap(text: &str, width: f32, size: u16) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        let candidate = if current.is_empty() { word.to_owned() } else { format!("{current} {word}") };
        if !current.is_empty() && measure_text(&candidate, font().as_ref(), size, 1.0).width > width {
            lines.push(std::mem::replace(&mut current, word.to_owned()));
        } else {
            current = candidate;
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

/// Keeps the scripts the embedded font can draw (Latin, Greek, Cyrillic and
/// common punctuation); drops the rest, such as emoji.
fn displayable(text: &str) -> String {
    text.chars()
        .filter_map(|c| match c as u32 {
            _ if c.is_whitespace() => Some(' '),
            0x21..=0x7E | 0xA0..=0x24F | 0x370..=0x3FF | 0x400..=0x52F | 0x2010..=0x2027 | 0x2030..=0x203A => Some(c),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::displayable;

    #[test]
    fn keeps_russian_and_drops_emoji() {
        assert_eq!(displayable("Отличный ход! \u{1F600} «Конь» — молодец…"), "Отличный ход!  «Конь» — молодец…");
    }
}

fn start_mcp() -> Option<Arc<mcp::Bridge>> {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--no-mcp") {
        return None;
    }
    let port = args
        .iter()
        .position(|a| a == "--port")
        .and_then(|i| args.get(i + 1))
        .and_then(|p| p.parse().ok())
        .unwrap_or(mcp::DEFAULT_PORT);
    let bridge = Arc::new(mcp::Bridge::default());
    match mcp::serve(bridge.clone(), port) {
        Ok(()) => {
            eprintln!("AI coach MCP server: http://127.0.0.1:{port}/mcp");
            Some(bridge)
        }
        Err(e) => {
            eprintln!("Could not start MCP server on port {port}: {e}");
            None
        }
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    match load_ttf_font_from_bytes(FONT_BYTES) {
        Ok(f) => FONT.with(|slot| *slot.borrow_mut() = Some(f)),
        Err(e) => eprintln!("Could not load the embedded font, using the default one: {e}"),
    }
    let mut app = App::new(start_mcp());
    loop {
        app.poll_turn();
        app.handle_input();
        if app.job.is_none() && app.game.pos.side != app.human && app.game.outcome().is_none() {
            app.start_turn(None);
        }
        app.sync_bridge();
        app.draw();
        next_frame().await;
    }
}
