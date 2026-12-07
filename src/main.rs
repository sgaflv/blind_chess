pub(crate) mod board;
pub(crate) mod coach;
pub(crate) mod engine;
pub(crate) mod fog;
pub(crate) mod game;
pub(crate) mod i18n;
pub(crate) mod phrases;
pub(crate) mod render;
pub(crate) mod speech;

use board::{Color as Side, Kind, Move, Piece, Position, Square, file_of, rank_of, square, square_name};
use coach::{Comment, Summary, Tone, TurnReply, TurnRequest};
use engine::{MAX_LEVEL, MIN_LEVEL, Rng};
use game::{Game, Outcome};
use fog::Fog;
use i18n::{Gender, Lang};
use speech::Speaker;
use macroquad::prelude::*;
use std::cell::{Cell, RefCell};
use phrases::Picker;
use std::sync::{Arc, Mutex};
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

/// DejaVu Sans: covers Latin and Cyrillic, for the English and Russian
/// texts. License: assets/DejaVuSans-LICENSE.txt.
const FONT_BYTES: &[u8] = include_bytes!("../assets/DejaVuSans.ttf");

/// Size of the layout. Everything is drawn in these units and scaled to
/// fit the window (see `view`).
const VIEW_W: f32 = PANEL_X + PANEL_W + 24.0;
const VIEW_H: f32 = BOARD_BOTTOM + BOARD_Y;

thread_local! {
    static FONT: RefCell<Option<Font>> = const { RefCell::new(None) };
    /// Screen pixels per layout unit, so text is rasterized at its real size.
    static TEXT_SCALE: Cell<f32> = const { Cell::new(1.0) };
}

fn font() -> Option<Font> {
    FONT.with(|f| f.borrow().clone())
}

/// A camera showing the whole layout as large as the window allows,
/// centered and with its proportions kept; and its scale.
fn view() -> (Camera2D, f32) {
    let (sw, sh) = (screen_width(), screen_height());
    let scale = (sw / VIEW_W).min(sh / VIEW_H).max(0.01);
    let (w, h) = (sw / scale, sh / scale);
    let mut camera = Camera2D::from_display_rect(Rect::new((VIEW_W - w) / 2.0, (VIEW_H - h) / 2.0, w, h));
    // from_display_rect has y pointing up on screen; the layout has y down.
    camera.zoom.y = -camera.zoom.y;
    (camera, scale)
}

/// The mouse position in layout units.
fn mouse() -> (f32, f32) {
    let p = view().0.screen_to_world(mouse_position().into());
    (p.x, p.y)
}

/// Font size in pixels and the scale that brings it back to `size` layout
/// units. The scale is rounded so resizing doesn't fill the glyph cache.
fn text_size(size: f32) -> (u16, f32) {
    let scale = TEXT_SCALE.with(|s| s.get());
    let px = (size * (scale * 4.0).round().max(1.0) / 4.0).round().max(1.0);
    (px as u16, size / px)
}

fn draw_label(text: &str, x: f32, y: f32, size: f32, color: Color) {
    let font = font();
    let (font_size, font_scale) = text_size(size);
    draw_text_ex(text, x, y, TextParams { font: font.as_ref(), font_size, font_scale, color, ..Default::default() });
}

fn measure(text: &str, size: f32) -> TextDimensions {
    let (font_size, font_scale) = text_size(size);
    measure_text(text, font().as_ref(), font_size, font_scale)
}

fn window_conf() -> Conf {
    Conf {
        window_title: "Blind Chess".to_owned(),
        window_width: VIEW_W as i32,
        window_height: VIEW_H as i32,
        window_resizable: true,
        ..Default::default()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    NewAsWhite,
    NewAsBlack,
    Undo,
    Hint,
    Flip,
    ToggleCoach,
    ToggleLang,
    CycleFog,
    ToggleVoice,
    Repeat,
    LevelDown,
    LevelUp,
}

/// Something the keyboard or TV remote can point at and press.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Square(Square),
    Button(Action),
    Promotion(Kind),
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
    lang: Lang,
    fog: Fog,
    voice_on: bool,
    /// The voice (and so the computer's grammatical gender in Russian).
    gender: Gender,
    speaker: Speaker,
    /// What was said since the player's last action, for Repeat.
    spoken: Vec<String>,
    /// What the keyboard or TV remote points at; None while using a mouse.
    focus: Option<Target>,
    last_mouse: (f32, f32),
    selected: Option<Square>,
    dragging: bool,
    promotion: Option<(Square, Square)>,
    job: Option<TurnJob>,
    comments: Vec<Comment>,
    hint: Option<Hint>,
    last_summary: Summary,
    announced_end: bool,
    rng: Rng,
    /// Chooses among phrasings, avoiding recent repeats (shared with the coach).
    phrases: Arc<Mutex<Picker>>,
}

impl App {
    fn new() -> Self {
        let mut app = App {
            game: Game::new(),
            human: Side::White,
            flipped: false,
            level: DEFAULT_LEVEL,
            coach_on: true,
            lang: Lang::Ru,
            fog: Fog::Off,
            voice_on: false,
            gender: Gender::Female,
            speaker: Speaker::new(),
            spoken: Vec::new(),
            focus: None,
            last_mouse: (0.0, 0.0),
            selected: None,
            dragging: false,
            promotion: None,
            job: None,
            comments: Vec::new(),
            hint: None,
            last_summary: Summary::default(),
            announced_end: false,
            rng: Rng::from_time(),
            phrases: Arc::new(Mutex::new(Picker::new(Rng::from_time().next_u64()))),
        };
        app.voice_on = app.speaker.available(app.lang);
        // A TV has no mouse: start with the remote's focus on the board.
        if cfg!(target_os = "android") {
            app.focus = Some(app.default_focus());
        }
        app.new_game(Side::White);
        if !app.voice_on {
            app.say(Tone::Info, app.lang.voice_missing());
        }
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
        let (y0, h, row, gap) = (124.0, 34.0, 42.0, 8.0);
        let half = (PANEL_W - gap) / 2.0;
        let left = |r: f32| Rect::new(PANEL_X, y0 + r * row, half, h);
        let right = |r: f32| Rect::new(PANEL_X + half + gap, y0 + r * row, half, h);
        let l = self.lang;
        vec![
            (Action::ToggleLang, Rect::new(PANEL_X + PANEL_W - 52.0, BOARD_Y + 4.0, 52.0, 34.0), l.code().to_owned()),
            (Action::NewAsWhite, left(0.0), l.play_as(Side::White).to_owned()),
            (Action::NewAsBlack, right(0.0), l.play_as(Side::Black).to_owned()),
            (Action::Undo, left(1.0), l.undo().to_owned()),
            (Action::Hint, right(1.0), l.hint().to_owned()),
            (Action::CycleFog, Rect::new(PANEL_X, y0 + 2.0 * row, PANEL_W, h), l.fog_button(self.fog).to_owned()),
            (Action::Flip, left(3.0), l.flip().to_owned()),
            (Action::ToggleCoach, right(3.0), l.coach_button(self.coach_on).to_owned()),
            (Action::ToggleVoice, left(4.0), l.voice_button(self.voice_on.then_some(self.gender)).to_owned()),
            (Action::Repeat, right(4.0), l.repeat().to_owned()),
            (Action::LevelDown, Rect::new(PANEL_X, y0 + 5.0 * row, 44.0, h), "-".to_owned()),
            (Action::LevelUp, Rect::new(PANEL_X + PANEL_W - 44.0, y0 + 5.0 * row, 44.0, h), "+".to_owned()),
        ]
    }

    fn promo_rects(&self) -> Vec<(Kind, Rect)> {
        let total = 4.0 * SQ + 3.0 * 8.0;
        let x0 = BOARD_X + 4.0 * SQ - total / 2.0;
        let y0 = BOARD_Y + 4.0 * SQ - SQ / 2.0;
        PROMO_CHOICES.iter().enumerate().map(|(i, &k)| (k, Rect::new(x0 + i as f32 * (SQ + 8.0), y0, SQ, SQ))).collect()
    }

    // ---- game flow ---------------------------------------------------------

    fn pick(&self, key: &'static str, options: Vec<String>) -> String {
        self.phrases.lock().unwrap_or_else(|e| e.into_inner()).pick(key, options)
    }

    fn say(&mut self, tone: Tone, text: impl Into<String>) {
        let text = text.into();
        if self.voice_on {
            self.speaker.say(self.lang, self.gender, &text);
        }
        self.spoken.push(text.clone());
        self.comments.push(Comment::new(tone, text));
        if self.comments.len() > 100 {
            self.comments.remove(0);
        }
    }

    /// Stops reading out old comments: the player has moved on.
    fn hush(&mut self) {
        self.speaker.stop();
        self.spoken.clear();
    }

    fn repeat(&self) {
        self.speaker.stop();
        let lines = if self.spoken.is_empty() { self.comments.last().map(|c| &c.text).into_iter().collect() } else { self.spoken.iter().collect::<Vec<_>>() };
        for text in lines {
            self.speaker.say(self.lang, self.gender, text);
        }
    }

    /// Cycles the voice: female, male, off.
    fn toggle_voice(&mut self) {
        self.hush();
        if self.voice_on && self.gender == Gender::Female {
            self.gender = Gender::Male;
            self.say(Tone::Info, self.lang.voice_is(self.gender));
        } else if self.voice_on {
            self.voice_on = false;
            self.say(Tone::Info, self.lang.voice_off());
        } else if self.speaker.available(self.lang) {
            self.voice_on = true;
            self.gender = Gender::Female;
            self.say(Tone::Info, self.lang.voice_is(self.gender));
        } else {
            self.say(Tone::Info, self.lang.voice_missing());
        }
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
        self.hush();
        self.cancel_job();
        self.reset_selection();
        self.game = Game::new();
        self.human = human;
        self.flipped = human == Side::Black;
        self.hint = None;
        self.last_summary = Summary::default();
        self.announced_end = false;
        self.comments.clear();
        let text = self.pick("new_game", self.lang.new_game(human, self.level));
        self.say(Tone::Info, text);
    }

    fn undo(&mut self) {
        self.hush();
        self.cancel_job();
        self.reset_selection();
        // Step back to the previous position where it is the human's turn.
        if !self.game.undo() {
            return;
        }
        while self.game.pos.side != self.human && self.game.undo() {}
        self.announced_end = false;
        self.hint = None;
        let text = self.pick("move_taken_back", self.lang.move_taken_back());
        self.say(Tone::Info, text);
    }

    fn play_human(&mut self, mv: Move) {
        self.hush();
        let before = self.game.pos;
        self.game.play(mv);
        self.reset_selection();
        self.hint = None;
        self.start_turn(Some((before, mv)));
    }

    /// Hands the turn to the background thread: judge the player's move (if
    /// any) and, unless the game is over, pick the computer's reply.
    fn start_turn(&mut self, human_move: Option<(Position, Move)>) {
        let game_over = self.game.outcome().is_some();
        // The computer's move before the player's: did it capture?
        let last_capture = match human_move {
            Some(_) => self.game.moves.len().checked_sub(2).and_then(|i| self.game.capture(i)),
            None => None,
        };
        let req = TurnRequest {
            human: self.human,
            level: self.level,
            lang: self.lang,
            fog: self.fog,
            gender: self.gender,
            human_move,
            pos: self.game.pos,
            history: self.game.hashes().to_vec(),
            game_over,
            already_warned: self.last_summary.warned.clone(),
            last_idea: self.last_summary.idea,
            last_capture,
            seed: self.rng.next_u64(),
            phrases: self.phrases.clone(),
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
        self.last_summary = reply.summary;
        self.check_game_over();
    }

    fn check_game_over(&mut self) {
        let Some(outcome) = self.game.outcome() else { return };
        if self.announced_end {
            return;
        }
        self.announced_end = true;
        let text = match outcome {
            Outcome::Checkmate { winner } if winner == self.human => self.pick("you_won", self.lang.you_won()),
            Outcome::Checkmate { .. } => self.pick("i_won", self.lang.i_won()),
            draw => self.pick("draw", self.lang.draw(draw)),
        };
        self.say(Tone::Result, text);
    }

    fn show_hint(&mut self) {
        if !self.human_to_move() {
            return;
        }
        self.hush();
        let hash = self.game.pos.hash();
        if let Some(h) = &mut self.hint
            && h.hash == hash
        {
            h.stage = 2;
            let san = self.lang.san(&self.game.pos.san(h.mv));
            let text = self.pick("hint_move", self.lang.hint_move(&san));
            self.say(Tone::Tip, text);
            return;
        }
        let stop = AtomicBool::new(false);
        let scored = engine::analyze(&self.game.pos, self.game.hashes(), 4, Duration::from_millis(400), &stop);
        if let Some(&(mv, _)) = scored.first()
            && let Some(p) = self.game.pos.board[mv.from]
        {
            self.hint = Some(Hint { hash, mv, stage: 1 });
            let text = self.pick("hint_piece", self.lang.hint_piece(p.kind, &square_name(mv.from)));
            self.say(Tone::Tip, text);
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

    // ---- status ------------------------------------------------------------

    fn status_text(&self) -> String {
        match self.game.outcome() {
            Some(o) => self.lang.outcome(o),
            None if self.computer_thinking() => self.lang.thinking().to_owned(),
            None if self.game.pos.side == self.human => self.lang.your_move(self.human),
            None => self.lang.computer_to_move().to_owned(),
        }
    }

    /// Whether the computer's pieces are hidden right now (blind modes,
    /// until the game ends).
    fn fog_active(&self) -> bool {
        self.fog != Fog::Off && self.game.outcome().is_none()
    }

    /// Squares whose pieces the player can see: in the blind modes, their
    /// own pieces, what the flashlight reaches, and the computer's last move.
    fn visible(&self) -> [bool; 64] {
        if !self.fog_active() {
            return [true; 64];
        }
        let pos = &self.game.pos;
        let mut seen = self.fog.sees(pos, self.human);
        if pos.side == self.human
            && let Some(m) = self.game.last_move()
        {
            seen[m.to] = true;
        }
        seen
    }

    /// The move list. In the blind modes the computer's moves are hidden,
    /// except its latest one, which the board shows anyway.
    fn move_text(&self) -> String {
        let n = self.game.moves.len();
        let human_white = self.human == Side::White;
        let text: Vec<String> = self
            .game
            .moves
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let computers = (i % 2 == 0) != human_white;
                if computers && i + 1 != n && self.fog_active() { "?".to_owned() } else { self.lang.san(&m.san) }
            })
            .collect();
        text.chunks(2)
            .enumerate()
            .map(|(i, pair)| format!("{}.{}", i + 1, pair.join(" ")))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Exits the game while the window and its OpenGL context still exist.
    ///
    /// Letting miniquad close the window crashes on exit with Mesa drivers
    /// (seen with AMD radeonsi): it destroys the GL context while it is still
    /// current, then closes the X display, and Mesa's exit-time cleanup later
    /// touches that context and segfaults.
    fn quit(&mut self) -> ! {
        self.cancel_job();
        self.speaker.shutdown();
        std::process::exit(0);
    }

    // ---- input -------------------------------------------------------------

    fn handle_input(&mut self) {
        let (mx, my) = mouse();
        let pressed = is_mouse_button_pressed(MouseButton::Left);
        let released = is_mouse_button_released(MouseButton::Left);
        // Raw screen position: on a TV it stays at (0, 0), as there is no mouse.
        let raw = mouse_position();
        if pressed || raw != self.last_mouse {
            // The mouse is in use: hide the keyboard focus.
            self.last_mouse = raw;
            self.focus = None;
        }

        if !self.human_to_move() && self.promotion.is_none() {
            self.selected = None;
            self.dragging = false;
        }
        if self.promotion.is_some() && self.focus.is_some_and(|f| !matches!(f, Target::Promotion(_))) {
            self.focus = Some(Target::Promotion(Kind::Queen));
        }

        // Keyboard and TV remote: the D-pad arrives as arrow keys, OK as Enter.
        for (key, dir) in [(KeyCode::Up, vec2(0.0, -1.0)), (KeyCode::Down, vec2(0.0, 1.0)), (KeyCode::Left, vec2(-1.0, 0.0)), (KeyCode::Right, vec2(1.0, 0.0))] {
            if is_key_pressed(key) {
                self.move_focus(dir);
            }
        }
        if [KeyCode::Enter, KeyCode::KpEnter, KeyCode::Space].into_iter().any(is_key_pressed) {
            match self.focus.and_then(|t| self.target_rect(t)) {
                Some(r) => {
                    let c = r.center();
                    self.press(c.x, c.y);
                    self.release(c.x, c.y);
                }
                None => self.focus = Some(self.default_focus()),
            }
        }
        if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::Back) {
            self.back();
        }

        if pressed {
            self.press(mx, my);
        }
        if released {
            self.release(mx, my);
        }
    }

    /// A click (or OK on the remote) at a point of the layout.
    fn press(&mut self, mx: f32, my: f32) {
        for (action, rect, _) in self.buttons() {
            if rect.contains(vec2(mx, my)) {
                self.press_button(action);
                return;
            }
        }

        if let Some((from, to)) = self.promotion {
            let choice = self.promo_rects().into_iter().find(|(_, r)| r.contains(vec2(mx, my)));
            self.promotion = None;
            if let Some((kind, _)) = choice {
                self.play_human(Move { from, to, promo: Some(kind) });
            }
            return;
        }

        if !self.human_to_move() {
            return;
        }
        let Some(s) = self.square_at(mx, my) else {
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

    /// The end of a drag.
    fn release(&mut self, mx: f32, my: f32) {
        if !self.dragging {
            return;
        }
        self.dragging = false;
        if let (Some(sel), Some(s)) = (self.selected, self.square_at(mx, my))
            && sel != s
            && self.human_to_move()
        {
            self.try_move(sel, s);
        }
    }

    fn press_button(&mut self, action: Action) {
            match action {
                Action::NewAsWhite => self.new_game(Side::White),
                Action::NewAsBlack => self.new_game(Side::Black),
                Action::Undo => self.undo(),
                Action::Hint => self.show_hint(),
                Action::Flip => self.flipped = !self.flipped,
                Action::ToggleCoach => self.coach_on = !self.coach_on,
                Action::ToggleLang => {
                    self.hush();
                    self.lang = self.lang.toggled();
                    self.say(Tone::Info, self.lang.switched());
                    if self.voice_on && !self.speaker.available(self.lang) {
                        self.voice_on = false;
                        self.say(Tone::Info, self.lang.voice_missing());
                    }
                }
                Action::CycleFog => {
                    self.hush();
                    self.fog = self.fog.next();
                    self.say(Tone::Info, self.lang.fog_explained(self.fog));
                }
                Action::ToggleVoice => self.toggle_voice(),
                Action::Repeat => self.repeat(),
                Action::LevelDown => self.level = (self.level - 1).max(MIN_LEVEL),
                Action::LevelUp => self.level = (self.level + 1).min(MAX_LEVEL),
            }
    }

    /// Escape, or Back on the remote: cancel what is in progress; on a TV,
    /// leave the game when there is nothing to cancel.
    fn back(&mut self) {
        if self.promotion.take().is_some() {
            self.focus = self.focus.map(|_| self.default_focus());
        } else if self.selected.take().is_some() {
            self.dragging = false;
        } else if cfg!(target_os = "android") {
            self.quit();
        }
    }

    // ---- keyboard / remote focus -------------------------------------------

    /// Where the focus starts: the player's king.
    fn default_focus(&self) -> Target {
        Target::Square(self.game.pos.king_square(self.human).unwrap_or(0))
    }

    fn target_rect(&self, target: Target) -> Option<Rect> {
        match target {
            Target::Square(s) => {
                let (x, y) = self.square_origin(s);
                Some(Rect::new(x, y, SQ, SQ))
            }
            Target::Button(a) => self.buttons().into_iter().find(|(b, _, _)| *b == a).map(|(_, r, _)| r),
            Target::Promotion(k) => self.promo_rects().into_iter().find(|(p, _)| *p == k).map(|(_, r)| r),
        }
    }

    /// Everything the focus can move to right now.
    fn focus_targets(&self) -> Vec<(Target, Rect)> {
        if self.promotion.is_some() {
            return self.promo_rects().into_iter().map(|(k, r)| (Target::Promotion(k), r)).collect();
        }
        let squares = (0..64).map(|s| (Target::Square(s), self.target_rect(Target::Square(s)).unwrap()));
        squares.chain(self.buttons().into_iter().map(|(a, r, _)| (Target::Button(a), r))).collect()
    }

    /// Moves the focus to the nearest target in direction `dir`, preferring
    /// targets straight ahead over ones off to the side.
    fn move_focus(&mut self, dir: Vec2) {
        let Some(from) = self.focus.and_then(|t| self.target_rect(t)) else {
            self.focus = Some(self.default_focus());
            return;
        };
        let c = from.center();
        let best = self
            .focus_targets()
            .into_iter()
            .filter_map(|(t, r)| {
                let d = r.center() - c;
                let ahead = d.dot(dir);
                let aside = d.perp_dot(dir).abs();
                (ahead > 1.0).then_some((t, ahead + 2.0 * aside))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((t, _)) = best {
            self.focus = Some(t);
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
        if let Some(r) = self.focus.and_then(|t| self.target_rect(t)) {
            draw_rectangle_lines(r.x - 3.0, r.y - 3.0, r.w + 6.0, r.h + 6.0, 6.0, Color::new(0.20, 0.80, 1.00, 1.0));
        }
    }

    fn draw_board(&self) {
        let pos = &self.game.pos;
        let last = self.game.last_move();
        let check_sq = pos.king_square(pos.side).filter(|_| pos.in_check(pos.side));
        let hint = self.hint.as_ref().filter(|h| h.hash == pos.hash());
        let (mx, my) = mouse();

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

        if self.fog == Fog::Flashlight && self.fog_active() {
            let lit = fog::lit(pos, self.human);
            for s in (0..64).filter(|&s| lit[s]) {
                let (x, y) = self.square_origin(s);
                draw_rectangle(x, y, SQ, SQ, Color::new(1.0, 0.93, 0.55, 0.35));
            }
        }

        let seen = self.visible();
        let dragged = if self.dragging { self.selected } else { None };
        for s in 0..64 {
            if let Some(p) = pos.board[s]
                && dragged != Some(s)
            {
                let (x, y) = self.square_origin(s);
                if seen[s] {
                    render::draw_piece(p, x, y, SQ);
                } else {
                    render::draw_shadow(x, y, SQ);
                }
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
            draw_label(self.lang.check(), PANEL_X, BOARD_Y + 86.0, 22.0, Color::new(1.0, 0.45, 0.4, 1.0));
        }

        let (mx, my) = mouse();
        let buttons = self.buttons();
        for (_, rect, label) in &buttons {
            let hover = rect.contains(vec2(mx, my));
            let fill = if hover { Color::new(0.33, 0.36, 0.42, 1.0) } else { Color::new(0.25, 0.27, 0.31, 1.0) };
            draw_rectangle(rect.x, rect.y, rect.w, rect.h, fill);
            draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 1.0, Color::new(0.45, 0.47, 0.52, 1.0));
            let size = if label.chars().count() == 1 { 28 } else { 17 };
            let dims = measure(label, size as f32);
            draw_label(label, rect.x + (rect.w - dims.width) / 2.0, rect.y + rect.h / 2.0 + dims.height / 2.0, size as f32, TEXT);
        }
        let level_row = buttons.last().unwrap().1;
        let level = self.lang.level_line(self.level);
        // Between the - and + buttons: shrink the text if it doesn't fit.
        let room = PANEL_W - 2.0 * (44.0 + 6.0);
        let size = (20.0 * room / measure(&level, 20.0).width).min(20.0);
        let dims = measure(&level, size);
        draw_label(&level, PANEL_X + (PANEL_W - dims.width) / 2.0, level_row.y + level_row.h / 2.0 + size / 3.0, size, TEXT);

        // Coach messages, newest at the bottom.
        let (box_top, box_bottom) = (level_row.y + level_row.h + 12.0, BOARD_BOTTOM - 92.0);
        draw_rectangle(PANEL_X, box_top, PANEL_W, box_bottom - box_top, Color::new(0.11, 0.12, 0.13, 1.0));
        draw_label(self.lang.coach_title(), PANEL_X + 10.0, box_top + 22.0, 20.0, DIM_TEXT);
        let line_h = 20.0;
        let mut lines: Vec<(String, Color, bool)> = Vec::new();
        for c in self.comments.iter().rev().take(30).rev() {
            for (i, line) in wrap(&c.text, PANEL_W - 20.0, 18).into_iter().enumerate() {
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
        draw_label(self.lang.moves_title(), PANEL_X, box_bottom + 24.0, 20.0, DIM_TEXT);
        let move_lines = wrap(&self.move_text(), PANEL_W, 18);
        for (i, line) in move_lines.iter().skip(move_lines.len().saturating_sub(3)).enumerate() {
            draw_label(line, PANEL_X, box_bottom + 46.0 + i as f32 * 20.0, 18.0, TEXT);
        }
    }

    fn draw_promotion(&self) {
        draw_rectangle(BOARD_X, BOARD_Y, 8.0 * SQ, 8.0 * SQ, Color::new(0.0, 0.0, 0.0, 0.5));
        let (mx, my) = mouse();
        for (kind, r) in self.promo_rects() {
            let hover = r.contains(vec2(mx, my));
            draw_rectangle(r.x, r.y, r.w, r.h, if hover { LIGHT } else { Color::new(0.85, 0.85, 0.85, 1.0) });
            draw_rectangle_lines(r.x, r.y, r.w, r.h, 2.0, BLACK);
            render::draw_piece(Piece::new(self.human, kind), r.x, r.y, SQ);
        }
        let msg = self.lang.choose_promotion();
        let dims = measure(msg, 24.0);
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
        if !current.is_empty() && measure(&candidate, size as f32).width > width {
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

#[macroquad::main(window_conf)]
pub async fn main() {
    match load_ttf_font_from_bytes(FONT_BYTES) {
        Ok(f) => FONT.with(|slot| *slot.borrow_mut() = Some(f)),
        Err(e) => eprintln!("Could not load the embedded font, using the default one: {e}"),
    }
    let mut app = App::new();
    // Handle the close button ourselves: see `quit`.
    prevent_quit();
    loop {
        if is_quit_requested() {
            app.quit();
        }
        app.poll_turn();
        app.handle_input();
        if app.job.is_none() && app.game.pos.side != app.human && app.game.outcome().is_none() {
            app.start_turn(None);
        }
        let (camera, scale) = view();
        TEXT_SCALE.with(|s| s.set(scale));
        set_camera(&camera);
        app.draw();
        next_frame().await;
    }
}
