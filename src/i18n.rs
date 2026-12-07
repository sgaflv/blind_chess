//! Every player-visible text, in English and Russian.
//!
//! Russian lines address the player informally ("ты", as with a child) and
//! avoid past-tense verbs about the player, whose gender is unknown.

use crate::board::{Color, Kind};
use crate::game::Outcome;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    En,
    Ru,
}

/// Russian noun forms of a piece: (nominative, accusative, feminine).
fn ru_piece(kind: Kind) -> (&'static str, &'static str, bool) {
    match kind {
        Kind::Pawn => ("пешка", "пешку", true),
        Kind::Knight => ("конь", "коня", false),
        Kind::Bishop => ("слон", "слона", false),
        Kind::Rook => ("ладья", "ладью", true),
        Kind::Queen => ("ферзь", "ферзя", false),
        Kind::King => ("король", "короля", false),
    }
}

/// "твой конь" / "твоя ладья".
fn ru_your(kind: Kind) -> String {
    let (nom, _, fem) = ru_piece(kind);
    format!("{} {nom}", if fem { "твоя" } else { "твой" })
}

/// Accusative with a possessive stem: "мо" gives "моего коня" / "мою ладью".
fn ru_acc(stem: &str, kind: Kind) -> String {
    let (_, acc, fem) = ru_piece(kind);
    format!("{stem}{} {acc}", if fem { "ю" } else { "его" })
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// "ход" in the form that goes with `n`: 1 ход, 2 хода, 5 ходов.
fn ru_moves(n: i32) -> &'static str {
    match (n % 10, n % 100) {
        (1, r) if r != 11 => "ход",
        (2..=4, r) if !(12..=14).contains(&r) => "хода",
        _ => "ходов",
    }
}

impl Lang {
    pub fn toggled(self) -> Lang {
        match self {
            Lang::En => Lang::Ru,
            Lang::Ru => Lang::En,
        }
    }

    /// Short label for the language button.
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "EN",
            Lang::Ru => "RU",
        }
    }

    fn t(self, en: &'static str, ru: &'static str) -> &'static str {
        match self {
            Lang::En => en,
            Lang::Ru => ru,
        }
    }

    /// Rewrites standard (English) move notation with Russian piece letters:
    /// Nf3 becomes Кf3, Qxe5+ becomes Фxe5+.
    pub fn san(self, san: &str) -> String {
        if self == Lang::En {
            return san.to_owned();
        }
        san.chars()
            .map(|c| match c {
                'K' => "Кр".to_owned(),
                'Q' => "Ф".to_owned(),
                'R' => "Л".to_owned(),
                'B' => "С".to_owned(),
                'N' => "К".to_owned(),
                c => c.to_string(),
            })
            .collect()
    }

    // ---- judging the player's move ---------------------------------------

    pub fn missed_mate(self, best: &str) -> String {
        match self {
            Lang::En => format!("You had a checkmate there with {best}! Look for checks first."),
            Lang::Ru => format!("Здесь был мат: {best}! Всегда сначала ищи шахи."),
        }
    }

    pub fn excellent(self) -> &'static [&'static str] {
        match self {
            Lang::En => &["Excellent move! That was the best move here.", "Wow, great find!", "Brilliant! That's exactly what I was afraid of."],
            Lang::Ru => &["Превосходно! Это лучший ход в этой позиции.", "Ух ты, отличная находка!", "Блестяще! Именно этого я и боялся."],
        }
    }

    pub fn good(self) -> &'static [&'static str] {
        match self {
            Lang::En => &["Good move.", "Nice, solid move.", "Good thinking!", "That's a sensible move."],
            Lang::Ru => &["Хороший ход.", "Неплохо, надёжный ход.", "Хорошо придумано!", "Разумный ход."],
        }
    }

    pub fn castled(self) -> &'static str {
        self.t("Castling - a great way to keep your king safe!", "Рокировка — отличный способ спрятать короля!")
    }

    pub fn won_piece(self, kind: Kind) -> String {
        match self {
            Lang::En => format!("Nice, you won my {}!", kind.name()),
            Lang::Ru => format!("Отлично, ты забираешь {}!", ru_acc("мо", kind)),
        }
    }

    pub fn promoted(self) -> &'static str {
        self.t("A new queen! Well done.", "Новый ферзь! Молодец.")
    }

    pub fn ok_move(self, best: &str) -> String {
        match self {
            Lang::En => format!("Not bad. {best} was a little stronger, though."),
            Lang::Ru => format!("Неплохо. Но ход {best} был чуть сильнее."),
        }
    }

    pub fn inaccuracy(self, best: &str) -> String {
        match self {
            Lang::En => format!("Hmm, {best} would have been a bit better."),
            Lang::Ru => format!("Хм, ход {best} был бы немного лучше."),
        }
    }

    pub fn can_be_captured(self, kind: Kind, square: &str, best: &str) -> String {
        match self {
            Lang::En => format!("Your {} on {square} can be captured. {best} was better.", kind.name()),
            Lang::Ru => format!("{} на {square} можно взять. Ход {best} был лучше.", capitalize(&ru_your(kind))),
        }
    }

    pub fn much_better(self, best: &str) -> String {
        match self {
            Lang::En => format!("{best} was much better."),
            Lang::Ru => format!("Ход {best} был гораздо лучше."),
        }
    }

    pub fn mistake(self) -> &'static [&'static str] {
        match self {
            Lang::En => &["Careful, that's a mistake.", "Hmm, that's not the best."],
            Lang::Ru => &["Осторожно, это ошибка.", "Хм, это не лучший ход."],
        }
    }

    pub fn blunder(self) -> &'static [&'static str] {
        match self {
            Lang::En => &["Oops! That was a blunder.", "Uh-oh, that move loses material."],
            Lang::Ru => &["Ой! Это грубая ошибка.", "Ой-ой, этот ход теряет материал."],
        }
    }

    pub fn try_undo(self) -> &'static str {
        self.t("You can press Undo to try again.", "Нажми «Ход назад», чтобы попробовать снова.")
    }

    // ---- the computer's move ---------------------------------------------

    pub fn i_castle(self, san: &str) -> String {
        match self {
            Lang::En => format!("I castle ({san})."),
            Lang::Ru => format!("Я делаю рокировку ({san})."),
        }
    }

    pub fn i_take(self, kind: Kind, square: &str, san: &str) -> String {
        match self {
            Lang::En => format!("I take your {} on {square} ({san}).", kind.name()),
            Lang::Ru => format!("Я беру {} на {square} ({san}).", ru_acc("тво", kind)),
        }
    }

    pub fn i_check(self, san: &str) -> String {
        match self {
            Lang::En => format!("{san} - check!"),
            Lang::Ru => format!("{san} — шах!"),
        }
    }

    pub fn i_play(self, san: &str) -> String {
        match self {
            Lang::En => format!("I play {san}."),
            Lang::Ru => format!("Мой ход: {san}."),
        }
    }

    // ---- advice before the player's move ---------------------------------

    pub fn in_check(self) -> &'static str {
        self.t("You're in check! You must protect your king.", "Тебе шах! Нужно защитить короля.")
    }

    pub fn under_attack(self, kind: Kind, square: &str) -> String {
        match self {
            Lang::En => format!("Careful with your {} on {square} - it's under attack!", kind.name()),
            Lang::Ru => format!("Осторожно: {} на {square} под ударом!", ru_your(kind)),
        }
    }

    pub fn mate_in(self, n: i32) -> String {
        match self {
            Lang::En => {
                let moves = if n == 1 { "one move".to_owned() } else { format!("{n} moves") };
                format!("You can checkmate me in {moves}! Can you find it?")
            }
            Lang::Ru => {
                let moves = if n == 1 { "один ход".to_owned() } else { format!("{n} {}", ru_moves(n)) };
                format!("Ты можешь поставить мне мат в {moves}! Найдёшь?")
            }
        }
    }

    pub fn can_win_something(self) -> &'static str {
        self.t(
            "I think I made a mistake... Look carefully: can you win something?",
            "Кажется, я ошибся... Посмотри внимательно: можно что-нибудь выиграть?",
        )
    }

    pub fn strong_move_exists(self) -> &'static str {
        self.t("There's a really strong move here. Try to find it!", "Здесь есть очень сильный ход. Попробуй его найти!")
    }

    pub fn tip_castle(self) -> &'static str {
        self.t(
            "Tip: try castling soon to keep your king safe.",
            "Совет: сделай рокировку поскорее, чтобы король был в безопасности.",
        )
    }

    pub fn tip_develop(self) -> &'static str {
        self.t(
            "Tip: bring out your knights and bishops - they want to join the game!",
            "Совет: выводи коней и слонов — они тоже хотят играть!",
        )
    }

    pub fn tip_center(self) -> &'static str {
        self.t(
            "Tip: try to control the center of the board with your pawns and pieces.",
            "Совет: старайся занять центр доски пешками и фигурами.",
        )
    }

    // ---- user interface --------------------------------------------------

    pub fn level_description(self, level: u8) -> &'static str {
        match level {
            1..=2 => self.t("beginner", "новичок"),
            3..=4 => self.t("easy", "лёгкий"),
            5..=6 => self.t("medium", "средний"),
            7..=8 => self.t("hard", "сложный"),
            _ => self.t("expert", "эксперт"),
        }
    }

    pub fn level_line(self, level: u8) -> String {
        match self {
            Lang::En => format!("Level {level} of 10 ({})", self.level_description(level)),
            Lang::Ru => format!("Уровень {level} из 10 ({})", self.level_description(level)),
        }
    }

    pub fn play_as(self, color: Color) -> &'static str {
        match color {
            Color::White => self.t("Play as White", "Играть белыми"),
            Color::Black => self.t("Play as Black", "Играть чёрными"),
        }
    }

    pub fn undo(self) -> &'static str {
        self.t("Undo", "Ход назад")
    }

    pub fn hint(self) -> &'static str {
        self.t("Hint", "Подсказка")
    }

    pub fn flip(self) -> &'static str {
        self.t("Flip board", "Перевернуть")
    }

    pub fn coach_button(self, on: bool) -> &'static str {
        match (self, on) {
            (Lang::En, true) => "Coach: on",
            (Lang::En, false) => "Coach: off",
            (Lang::Ru, true) => "Тренер: вкл",
            (Lang::Ru, false) => "Тренер: выкл",
        }
    }

    pub fn coach_title(self) -> &'static str {
        self.t("Coach", "Тренер")
    }

    pub fn moves_title(self) -> &'static str {
        self.t("Moves", "Ходы")
    }

    pub fn check(self) -> &'static str {
        self.t("Check!", "Шах!")
    }

    pub fn choose_promotion(self) -> &'static str {
        self.t("Choose promotion piece", "Выбери фигуру для превращения")
    }

    pub fn switched(self) -> &'static str {
        self.t("Language: English.", "Язык: русский.")
    }

    pub fn voice_button(self, on: bool) -> &'static str {
        match (self, on) {
            (Lang::En, true) => "Voice: on",
            (Lang::En, false) => "Voice: off",
            (Lang::Ru, true) => "Голос: вкл",
            (Lang::Ru, false) => "Голос: выкл",
        }
    }

    pub fn repeat(self) -> &'static str {
        self.t("Repeat", "Повторить")
    }

    pub fn voice_on(self) -> &'static str {
        self.t("Voice on. Press Repeat to hear the coach again.", "Голос включён. Нажми «Повторить», чтобы послушать ещё раз.")
    }

    pub fn voice_off(self) -> &'static str {
        self.t("Voice off.", "Голос выключен.")
    }

    pub fn voice_missing(self) -> &'static str {
        self.t(
            "No speech program found. On Ubuntu: sudo apt install espeak-ng",
            "Не найдена программа озвучки. В Ubuntu: sudo apt install rhvoice rhvoice-russian",
        )
    }

    pub fn new_game(self, human: Color, level: u8) -> String {
        let desc = self.level_description(level);
        match self {
            Lang::En => format!(
                "New game! You play {}, I'm at level {level} ({desc}). Click or drag a piece to move. Stuck? Press Hint.",
                human.name()
            ),
            Lang::Ru => format!(
                "Новая партия! Ты играешь {}, я на уровне {level} ({desc}). Нажми на фигуру или перетащи её. Не знаешь, как сходить? Нажми «Подсказка».",
                if human == Color::White { "белыми" } else { "чёрными" }
            ),
        }
    }

    pub fn move_taken_back(self) -> &'static str {
        self.t("Move taken back. Have another look!", "Ход отменён. Посмотри ещё раз!")
    }

    pub fn hint_piece(self, kind: Kind, square: &str) -> String {
        match self {
            Lang::En => format!("Hint: look at your {} on {square}. (Press Hint again to see the move.)", kind.name()),
            Lang::Ru => format!(
                "Подсказка: посмотри на {} на {square}. (Нажми «Подсказка» ещё раз, чтобы увидеть ход.)",
                ru_acc("сво", kind)
            ),
        }
    }

    pub fn hint_move(self, san: &str) -> String {
        match self {
            Lang::En => format!("Hint: try {san}."),
            Lang::Ru => format!("Подсказка: попробуй {san}."),
        }
    }

    pub fn thinking(self) -> &'static str {
        self.t("Computer is thinking...", "Компьютер думает...")
    }

    pub fn your_move(self, human: Color) -> String {
        match self {
            Lang::En => format!("Your move ({})", human.name()),
            Lang::Ru => format!("Твой ход ({})", if human == Color::White { "белые" } else { "чёрные" }),
        }
    }

    pub fn computer_to_move(self) -> &'static str {
        self.t("Computer to move", "Ход компьютера")
    }

    pub fn outcome(self, outcome: Outcome) -> String {
        match (self, outcome) {
            (Lang::En, Outcome::Checkmate { winner }) => format!("Checkmate - {} wins", winner.name()),
            (Lang::En, Outcome::Stalemate) => "Draw by stalemate".into(),
            (Lang::En, Outcome::FiftyMoves) => "Draw by 50-move rule".into(),
            (Lang::En, Outcome::Repetition) => "Draw by repetition".into(),
            (Lang::En, Outcome::InsufficientMaterial) => "Draw - insufficient material".into(),
            (Lang::Ru, Outcome::Checkmate { winner }) => {
                format!("Мат — победили {}", if winner == Color::White { "белые" } else { "чёрные" })
            }
            (Lang::Ru, Outcome::Stalemate) => "Ничья: пат".into(),
            (Lang::Ru, Outcome::FiftyMoves) => "Ничья по правилу 50 ходов".into(),
            (Lang::Ru, Outcome::Repetition) => "Ничья: повторение позиции".into(),
            (Lang::Ru, Outcome::InsufficientMaterial) => "Ничья: недостаточно материала".into(),
        }
    }

    pub fn you_won(self) -> &'static str {
        self.t(
            "Checkmate! You won - congratulations! Try a higher level next time?",
            "Мат! Победа за тобой — поздравляю! Может, попробуешь уровень повыше?",
        )
    }

    pub fn i_won(self) -> &'static str {
        self.t(
            "Checkmate. I won this time - but you can press Undo, or try a lower level. Want a rematch?",
            "Мат. В этот раз победа за мной — но можно нажать «Ход назад» или выбрать уровень пониже. Сыграем ещё?",
        )
    }

    pub fn draw(self, outcome: Outcome) -> String {
        match self {
            Lang::En => format!("{}. Well played!", self.outcome(outcome)),
            Lang::Ru => format!("{}. Хорошая игра!", self.outcome(outcome)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn russian_notation() {
        assert_eq!(Lang::Ru.san("Nf3"), "Кf3");
        assert_eq!(Lang::Ru.san("Qxe5+"), "Фxe5+");
        assert_eq!(Lang::Ru.san("Kg1"), "Крg1");
        assert_eq!(Lang::Ru.san("e8=Q#"), "e8=Ф#");
        assert_eq!(Lang::Ru.san("O-O"), "O-O");
        assert_eq!(Lang::En.san("Nf3"), "Nf3");
    }

    #[test]
    fn russian_grammar() {
        assert_eq!(Lang::Ru.won_piece(Kind::Rook), "Отлично, ты забираешь мою ладью!");
        assert_eq!(Lang::Ru.i_take(Kind::Knight, "c3", "Сxc3"), "Я беру твоего коня на c3 (Сxc3).");
        assert_eq!(Lang::Ru.under_attack(Kind::Queen, "d4"), "Осторожно: твой ферзь на d4 под ударом!");
        assert!(Lang::Ru.can_be_captured(Kind::Pawn, "e4", "d5").starts_with("Твоя пешка на e4"));
        assert_eq!(Lang::Ru.mate_in(2), "Ты можешь поставить мне мат в 2 хода! Найдёшь?");
        assert_eq!(Lang::Ru.mate_in(5), "Ты можешь поставить мне мат в 5 ходов! Найдёшь?");
    }
}
