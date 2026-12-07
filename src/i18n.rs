//! Every player-visible text, in English and Russian.
//!
//! Coach messages come in many phrasings each (the functions returning
//! `Vec<String>`); `phrases::Picker` chooses one, avoiding recent repeats.
//!
//! Russian lines address the player informally ("ты", as with a child) and
//! avoid past-tense verbs about the player, whose gender is unknown. The
//! computer's own past tense follows its voice (`Gender`).

use crate::board::{Color, Kind, square_name};
use crate::coach::{Concern, Hang, Idea, Reason};
use crate::fog::Fog;
use crate::game::Outcome;

/// Who the computer speaks as: Russian past tense depends on it
/// ("я ошибся" / "я ошиблась"). Follows the chosen voice.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gender {
    Female,
    Male,
}

impl Gender {
    /// The masculine or feminine form of a word.
    pub fn of<'a>(self, male: &'a str, female: &'a str) -> &'a str {
        match self {
            Gender::Male => male,
            Gender::Female => female,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    En,
    Ru,
}

// ---- Russian grammar helpers -----------------------------------------------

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

fn nom(kind: Kind) -> &'static str {
    ru_piece(kind).0
}

fn acc(kind: Kind) -> &'static str {
    ru_piece(kind).1
}

/// The form agreeing with the piece's gender: pg(rook, "остался", "осталась").
fn pg<'a>(kind: Kind, male: &'a str, female: &'a str) -> &'a str {
    if ru_piece(kind).2 { female } else { male }
}

/// "его" / "её" for a piece.
fn it(kind: Kind) -> &'static str {
    pg(kind, "его", "её")
}

/// "твой конь" / "твоя ладья".
fn your(kind: Kind) -> String {
    format!("{} {}", pg(kind, "твой", "твоя"), nom(kind))
}

/// "твоего коня" / "твою ладью".
fn your_acc(kind: Kind) -> String {
    format!("{} {}", pg(kind, "твоего", "твою"), acc(kind))
}

/// "мой конь" / "моя ладья".
fn my(kind: Kind) -> String {
    format!("{} {}", pg(kind, "мой", "моя"), nom(kind))
}

/// "моего коня" / "мою ладью".
fn my_acc(kind: Kind) -> String {
    format!("{} {}", pg(kind, "моего", "мою"), acc(kind))
}

/// "своего коня" / "свою ладью".
fn own_acc(kind: Kind) -> String {
    format!("{} {}", pg(kind, "своего", "свою"), acc(kind))
}

fn cap(s: &str) -> String {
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

/// "в один ход" / "в 3 хода".
fn ru_in(n: i32) -> String {
    if n == 1 { "в один ход".to_owned() } else { format!("в {n} {}", ru_moves(n)) }
}

fn en_in(n: i32) -> String {
    if n == 1 { "in one move".to_owned() } else { format!("in {n} moves") }
}

fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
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

    // ---- praise ---------------------------------------------------------

    pub fn excellent(self, me: Gender) -> Vec<String> {
        match self {
            Lang::En => strings(&[
                "Excellent move! That was the best move here.",
                "Wow, great find!",
                "Brilliant! That's exactly what I was afraid of.",
                "The strongest move! Keep it up.",
                "What a move! I didn't see that coming.",
                "Bravo! You couldn't have played better.",
                "Spot on! That's the best move.",
                "Great! That was the one really strong move.",
                "Well played! Now I'm in trouble.",
                "A master's move!",
                "Wow! You see the board like a real chess player.",
            ]),
            Lang::Ru => vec![
                "Превосходно! Это лучший ход в этой позиции.".into(),
                "Ух ты, отличная находка!".into(),
                format!("Блестяще! Именно этого я и {}.", me.of("боялся", "боялась")),
                "Сильнейший ход! Так держать.".into(),
                format!("Вот это ход! Не {}.", me.of("ожидал", "ожидала")),
                "Браво! Лучше и не придумаешь.".into(),
                "Точно в цель! Это лучший ход.".into(),
                "Здорово! Это был единственный по-настоящему сильный ход.".into(),
                "Отлично сыграно! Мне теперь непросто.".into(),
                "Мастерский ход!".into(),
                "Ого! Ты видишь доску как настоящий шахматист.".into(),
            ],
        }
    }

    pub fn good(self) -> Vec<String> {
        match self {
            Lang::En => strings(&[
                "Good move.",
                "Nice, solid move.",
                "Good thinking!",
                "That's a sensible move.",
                "Keep it up!",
                "That's right.",
                "Nice idea.",
                "Well done, a good move.",
                "A sturdy move.",
                "I like that move.",
                "Yes, that's how to play.",
                "Clever!",
            ]),
            Lang::Ru => strings(&[
                "Хороший ход.",
                "Неплохо, надёжный ход.",
                "Хорошо придумано!",
                "Разумный ход.",
                "Так держать!",
                "Правильно.",
                "Отличная идея.",
                "Молодец, хороший ход.",
                "Крепкий ход.",
                "Мне нравится этот ход.",
                "Да, так и надо играть.",
                "Умно!",
            ]),
        }
    }

    pub fn castled(self) -> Vec<String> {
        match self {
            Lang::En => strings(&[
                "Castling - a great way to keep your king safe!",
                "Your king is safe and your rook joins the game. Great!",
                "Castled! Your king can relax now.",
                "Right: castling both protects the king and develops the rook.",
                "The king is tucked away safely. Well done!",
                "Nice castling: the king is well hidden.",
            ]),
            Lang::Ru => strings(&[
                "Рокировка — отличный способ спрятать короля!",
                "Король в безопасности, а ладья вступает в игру. Отлично!",
                "Рокировка! Теперь твоему королю спокойнее.",
                "Правильно: рокировка — это и защита короля, и развитие ладьи.",
                "Король спрятался в домик. Молодец!",
                "Хорошая рокировка: король надёжно укрыт.",
            ]),
        }
    }

    pub fn won_piece(self, kind: Kind) -> Vec<String> {
        match self {
            Lang::En => {
                let k = kind.name();
                vec![
                    format!("Nice, you won my {k}!"),
                    format!("Got it! My {k} leaves the board."),
                    format!("Ouch! You take my {k}."),
                    format!("A good catch - my {k}!"),
                    format!("My {k} is gone..."),
                    format!("You win my {k}. Great!"),
                    format!("Taking my {k} was a great idea!"),
                    format!("Oh no, my {k} was easy prey."),
                ]
            }
            Lang::Ru => vec![
                format!("Отлично, ты забираешь {}!", my_acc(kind)),
                format!("Есть! {} уходит с доски.", cap(&my(kind))),
                format!("Ай! Ты забираешь {}.", my_acc(kind)),
                format!("Хороший улов — {}!", nom(kind)),
                format!("{} {}...", cap(&my(kind)), pg(kind, "пропал", "пропала")),
                format!("Ты выигрываешь {}. Здорово!", my_acc(kind)),
                format!("Забрать {} — отличная идея!", my_acc(kind)),
                format!("Эх, {} {} лёгкой добычей.", my(kind), pg(kind, "оказался", "оказалась")),
            ],
        }
    }

    pub fn promoted(self) -> Vec<String> {
        match self {
            Lang::En => strings(&[
                "A new queen! Well done.",
                "Your pawn made it all the way! Great.",
                "Promotion! Now you're much stronger.",
                "From pawn to queen - what a journey!",
                "A new piece on the board. Excellent!",
                "The pawn reached the last rank. Bravo!",
            ]),
            Lang::Ru => strings(&[
                "Новый ферзь! Молодец.",
                "Пешка дошла до конца доски! Здорово.",
                "Превращение! Теперь ты гораздо сильнее.",
                "Из пешки в ферзи — вот это путь!",
                "Новая фигура на доске. Отлично!",
                "Пешка добралась до последней горизонтали. Браво!",
            ]),
        }
    }

    // ---- small slips: "ok" and inaccuracies -----------------------------

    /// Opening words for an acceptable but not best move.
    pub fn ok_lead(self) -> Vec<String> {
        match self {
            Lang::En => strings(&[
                "Not bad.",
                "A decent move.",
                "That works.",
                "That's possible too.",
                "Quite reasonable.",
                "That'll do.",
                "Not a bad idea.",
                "That's playable.",
                "A normal move.",
                "Interesting.",
            ]),
            Lang::Ru => strings(&[
                "Неплохо.",
                "Нормальный ход.",
                "Годится.",
                "Так тоже можно.",
                "Вполне разумно.",
                "Сойдёт.",
                "Неплохая идея.",
                "Так играть можно.",
                "Ход нормальный.",
                "Интересно.",
            ]),
        }
    }

    /// Opening words for an inaccuracy.
    pub fn inaccuracy_lead(self) -> Vec<String> {
        match self {
            Lang::En => strings(&[
                "Not quite accurate.",
                "Not the strongest move.",
                "You could have played better.",
                "This move is a little weaker than it could be.",
                "A small inaccuracy.",
                "Almost, but not quite.",
                "Not bad, but not the best.",
                "Could be better.",
            ]),
            Lang::Ru => strings(&[
                "Неточно.",
                "Не самый сильный ход.",
                "Можно было сыграть лучше.",
                "Этот ход чуть слабее, чем мог бы быть.",
                "Небольшая неточность.",
                "Почти, но не совсем.",
                "Ход неплохой, но не лучший.",
                "Можно и лучше.",
            ]),
        }
    }

    /// "X was a bit stronger", without the final full stop: an
    /// explanation may follow after a colon.
    pub fn slightly_better(self, best: &str, me: Gender) -> Vec<String> {
        match self {
            Lang::En => vec![
                format!("{best} was a little stronger"),
                format!("{best} was slightly better"),
                format!("even more precise was {best}"),
                format!("I would have played {best}"),
                format!("{best} was worth considering"),
                format!("{best} would have been a bit more precise"),
                format!("a bit better was {best}"),
                format!("{best} was stronger"),
            ],
            Lang::Ru => vec![
                format!("Чуть сильнее был ход {best}"),
                format!("Немного лучше было {best}"),
                format!("Ещё точнее — {best}"),
                format!("Я бы {} {best}", me.of("сыграл", "сыграла")),
                format!("Стоило подумать о ходе {best}"),
                format!("Ход {best} был бы чуть точнее"),
                format!("Чуть лучше — {best}"),
                format!("Посильнее был ход {best}"),
            ],
        }
    }

    /// Why the better move is better (follows `slightly_better` after a colon).
    pub fn idea(self, idea: &Idea) -> Vec<String> {
        match (self, idea) {
            (Lang::En, Idea::Check) => strings(&["it gives check", "with check, leaving me fewer options", "it checks my king and takes the initiative"]),
            (Lang::Ru, Idea::Check) => strings(&["он объявляет шах", "с шахом — так у меня меньше выбора", "он ставит шах и перехватывает инициативу"]),
            (Lang::En, Idea::Castle) => strings(&["castling would hide your king", "it was time to tuck the king away", "after castling the king is safe"]),
            (Lang::Ru, Idea::Castle) => strings(&["рокировка надёжно спрятала бы короля", "пора было спрятать короля", "после рокировки король в безопасности"]),
            (Lang::En, Idea::Saves { kind, sq }) => {
                let (k, s) = (kind.name(), square_name(*sq));
                vec![
                    format!("it saves your {k} on {s}"),
                    format!("your {k} on {s} is under attack and needs looking after"),
                    format!("it takes care of your {k} on {s}"),
                ]
            }
            (Lang::Ru, Idea::Saves { kind, sq }) => {
                let s = square_name(*sq);
                vec![
                    format!("он спасает {} на {s}", your_acc(*kind)),
                    format!("{} на {s} под ударом, о {} стоило позаботиться", your(*kind), pg(*kind, "нём", "ней")),
                    format!("так {} на {s} {} бы в безопасности", your(*kind), pg(*kind, "был", "была")),
                ]
            }
            (Lang::En, Idea::Attacks { kind, sq }) => {
                let (k, s) = (kind.name(), square_name(*sq));
                vec![format!("it attacks my {k} on {s}"), format!("it goes after my {k} on {s}"), format!("then my {k} on {s} would be in danger")]
            }
            (Lang::Ru, Idea::Attacks { kind, sq }) => {
                let s = square_name(*sq);
                vec![
                    format!("он нападает на {} на {s}", my_acc(*kind)),
                    format!("он атакует {} на {s}", my_acc(*kind)),
                    format!("так {} на {s} {} бы под ударом", my(*kind), pg(*kind, "оказался", "оказалась")),
                ]
            }
            (Lang::En, Idea::Develops(kind)) => {
                let k = kind.name();
                vec![
                    format!("it brings your {k} into play"),
                    format!("that way your {k} joins the game sooner"),
                    "in the opening it's important to bring out your pieces".to_owned(),
                ]
            }
            (Lang::Ru, Idea::Develops(kind)) => vec![
                format!("он выводит в игру {}", acc(*kind)),
                format!("так {} быстрее вступает в игру", nom(*kind)),
                "в начале партии важно выводить фигуры".to_owned(),
            ],
            (Lang::En, Idea::Center) => strings(&["it takes the center", "that way you hold the center more firmly", "the center is the most important place in the opening"]),
            (Lang::Ru, Idea::Center) => strings(&["он занимает центр", "так ты крепче держишь центр", "центр доски — самое важное место в начале партии"]),
            (Lang::En, Idea::Promotes) => strings(&["it makes a new queen", "the pawn becomes a queen"]),
            (Lang::Ru, Idea::Promotes) => strings(&["он проводит пешку в ферзи", "пешка становится ферзём"]),
        }
    }

    /// What is wrong with the played move itself (a whole sentence).
    pub fn concern(self, concern: Concern) -> Vec<String> {
        match (self, concern) {
            (Lang::En, Concern::EarlyQueen) => strings(&[
                "It's too early for the queen: she's easy to attack.",
                "In the opening it's better to keep the queen safe - I'll chase her around.",
                "Bringing the queen out early rarely helps: knights and bishops first.",
            ]),
            (Lang::Ru, Concern::EarlyQueen) => strings(&[
                "Ферзя рано выводить: его легко атаковать.",
                "В начале партии ферзя лучше беречь — я буду его гонять.",
                "Ранний выход ферзя редко помогает: сначала кони и слоны.",
            ]),
            (Lang::En, Concern::KingWalk) => strings(&[
                "Better to castle than to walk the king around.",
                "Moving the king takes away the right to castle.",
                "In the opening the king is better off staying home.",
            ]),
            (Lang::Ru, Concern::KingWalk) => strings(&[
                "Королю лучше сделать рокировку, чем гулять самому.",
                "Ход королём лишает права на рокировку.",
                "В начале партии королю лучше сидеть дома.",
            ]),
            (Lang::En, Concern::RookPawn) => strings(&[
                "Edge pawn moves do little in the opening.",
                "An edge pawn isn't the most useful move early on.",
                "In the opening the center matters more than the edges.",
            ]),
            (Lang::Ru, Concern::RookPawn) => strings(&[
                "Ходы крайними пешками в начале партии мало что дают.",
                "Крайняя пешка — не самый полезный ход в начале.",
                "В начале важнее центр, а не края доски.",
            ]),
        }
    }

    // ---- mistakes ---------------------------------------------------------

    pub fn missed_mate(self, best: &str) -> Vec<String> {
        match self {
            Lang::En => vec![
                format!("You had a checkmate there, starting with {best}! Look for checks first."),
                format!("{best} would have led to checkmate! Always look for checks."),
                format!("Checkmate was so close: {best}!"),
                format!("There was a mate here, starting with {best}."),
                format!("Phew, lucky me: {best} led to checkmate."),
                format!("{best} was the way to checkmate. Look for checks first!"),
                format!("A missed mate! It started with {best}."),
                format!("Look closer: {best} would have won the game."),
            ],
            Lang::Ru => vec![
                format!("Здесь был путь к мату: {best}! Всегда сначала ищи шахи."),
                format!("Ход {best} вёл к мату! Перед каждым ходом проверяй шахи."),
                format!("Мат был совсем рядом: {best}!"),
                format!("А ведь здесь можно было поставить мат, начиная с хода {best}."),
                format!("Ух, мне повезло: ход {best} вёл к мату."),
                format!("Был ход {best}, и он вёл к мату. Ищи шахи в первую очередь!"),
                format!("Пропущен мат! Начать нужно было с хода {best}."),
                format!("Смотри внимательнее: ход {best} выигрывал партию."),
            ],
        }
    }

    pub fn mistake(self) -> Vec<String> {
        match self {
            Lang::En => strings(&[
                "Careful, that's a mistake.",
                "That's not the best move.",
                "Oops, a mistake!",
                "This move is a mistake.",
                "There's a mistake here.",
                "That's not how to play this.",
                "An unlucky move.",
                "That's a mistake - let's see why.",
                "Whoops, that's a slip.",
                "Attention: that's a mistake.",
            ]),
            Lang::Ru => strings(&[
                "Осторожно, это ошибка.",
                "Это не лучший ход.",
                "Ой, ошибка!",
                "Этот ход — ошибка.",
                "Тут ошибка.",
                "Так играть не стоило.",
                "Неудачный ход.",
                "Это ошибка, давай разберёмся.",
                "Ошибочка вышла.",
                "Внимание: это ошибка.",
            ]),
        }
    }

    pub fn blunder(self) -> Vec<String> {
        match self {
            Lang::En => strings(&[
                "Oops! That was a blunder.",
                "Uh-oh, that move loses material.",
                "Oh no, a serious mistake!",
                "That's a blunder!",
                "Ouch, that's a big mistake.",
                "A risky move - and an unlucky one.",
                "What a slip!",
                "Trouble: this move loses a lot.",
                "Stop! That's a big mistake.",
                "Oops! That's how games get lost.",
            ]),
            Lang::Ru => strings(&[
                "Ой! Это грубая ошибка.",
                "Ой-ой, этот ход теряет материал.",
                "Ай-ай-ай, серьёзная ошибка!",
                "Это зевок!",
                "Ох, это большая ошибка.",
                "Опасный ход — и неудачный.",
                "Вот это промах!",
                "Беда: этот ход многое теряет.",
                "Стоп! Это грубая ошибка.",
                "Упс! Так можно и проиграть.",
            ]),
        }
    }

    pub fn better_was(self, best: &str) -> Vec<String> {
        match self {
            Lang::En => vec![
                format!("{best} was better."),
                format!("The right move was {best}."),
                format!("You should have played {best}."),
                format!("{best} was stronger."),
                format!("{best} was much better."),
                format!("{best} would have saved the day."),
                format!("Better was {best}."),
                format!("A good option was {best}."),
            ],
            Lang::Ru => vec![
                format!("Лучше было {best}."),
                format!("Правильно было {best}."),
                format!("Нужно было сыграть {best}."),
                format!("Сильнее был ход {best}."),
                format!("Ход {best} был гораздо лучше."),
                format!("Выручал ход {best}."),
                format!("Надо было {best}."),
                format!("Хороший вариант был {best}."),
            ],
        }
    }

    pub fn try_undo(self) -> Vec<String> {
        match self {
            Lang::En => strings(&[
                "You can press Undo to try again.",
                "You can take the move back with Undo.",
                "Want to replay it? Press Undo.",
                "Try again - there's the Undo button.",
                "No worries: Undo fixes everything.",
                "If you like, take it back and find a better move.",
                "Undo gives you a second chance.",
                "You may take it back: press Undo.",
            ]),
            Lang::Ru => strings(&[
                "Нажми «Ход назад», чтобы попробовать снова.",
                "Можешь вернуть ход кнопкой «Ход назад».",
                "Хочешь переиграть? Нажми «Ход назад».",
                "Попробуй ещё раз — есть кнопка «Ход назад».",
                "Не страшно: «Ход назад» всё исправит.",
                "Если хочешь, верни ход и найди лучший.",
                "Кнопка «Ход назад» даст вторую попытку.",
                "Можно переходить: нажми «Ход назад».",
            ]),
        }
    }

    /// Explains a weak move. `realized`: the computer's reply really does
    /// what the reason says (it is announced right after), so the text says
    /// "and I'm doing it"; otherwise it says what the computer could have done.
    pub fn reason(self, reason: &Reason, realized: bool, me: Gender) -> Vec<String> {
        match self {
            Lang::En => en_reason(reason, realized),
            Lang::Ru => ru_reason(reason, realized, me),
        }
    }

    // ---- the computer's move ---------------------------------------------

    pub fn i_castle(self, san: &str) -> Vec<String> {
        match self {
            Lang::En => vec![
                format!("I castle ({san})."),
                format!("Hiding my king: {san}."),
                format!("Castling! ({san})"),
                format!("My king goes somewhere safe: {san}."),
                format!("Time for me to castle too: {san}."),
            ],
            Lang::Ru => vec![
                format!("Я делаю рокировку ({san})."),
                format!("Прячу короля: {san}."),
                format!("Рокировка! ({san})"),
                format!("Мой король уходит в безопасное место: {san}."),
                format!("Пора и мне сделать рокировку: {san}."),
            ],
        }
    }

    pub fn i_take(self, kind: Kind, square: &str, san: &str) -> Vec<String> {
        match self {
            Lang::En => {
                let k = kind.name();
                vec![
                    format!("I take your {k} on {square} ({san})."),
                    format!("I capture your {k} on {square} ({san})."),
                    format!("{san}: I take your {k}."),
                    format!("Taking your {k} on {square}: {san}."),
                    format!("Your {k} on {square} is mine! ({san})"),
                    format!("Yum! I'll have your {k} on {square} ({san})."),
                    format!("Your {k} on {square} leaves the board ({san})."),
                ]
            }
            Lang::Ru => vec![
                format!("Я беру {} на {square} ({san}).", your_acc(kind)),
                format!("Забираю {} на {square} ({san}).", your_acc(kind)),
                format!("{san}: забираю {}.", your_acc(kind)),
                format!("Беру {} на {square}: {san}.", your_acc(kind)),
                format!("{} на {square} — {}! ({san})", cap(&your(kind)), pg(kind, "мой", "моя")),
                format!("Ам! Съем-ка я {} на {square} ({san}).", your_acc(kind)),
                format!("{} на {square} уходит с доски ({san}).", cap(&your(kind))),
            ],
        }
    }

    pub fn i_check(self, san: &str) -> Vec<String> {
        match self {
            Lang::En => vec![
                format!("{san} - check!"),
                format!("Check! {san}."),
                format!("{san}, and that's check."),
                format!("Watch out, check: {san}."),
                format!("My move {san} - check to your king!"),
                format!("Check! My move: {san}."),
            ],
            Lang::Ru => vec![
                format!("{san} — шах!"),
                format!("Шах! {san}."),
                format!("{san}, и это шах."),
                format!("Внимание, шах: {san}."),
                format!("Мой ход {san} — шах твоему королю!"),
                format!("Шах! Мой ход: {san}."),
            ],
        }
    }

    pub fn i_play(self, san: &str) -> Vec<String> {
        match self {
            Lang::En => vec![
                format!("I play {san}."),
                format!("My move: {san}."),
                format!("I answer {san}."),
                format!("My reply is {san}."),
                format!("I'll play {san}."),
                format!("Let's see... {san}."),
                format!("I choose {san}."),
                format!("All right, {san}."),
                format!("I go {san}."),
                format!("And I play {san}."),
            ],
            Lang::Ru => vec![
                format!("Мой ход: {san}."),
                format!("Я хожу {san}."),
                format!("Отвечаю: {san}."),
                format!("Мой ответ — {san}."),
                format!("Сыграю {san}."),
                format!("Пожалуй, {san}."),
                format!("Я выбираю {san}."),
                format!("Так, {san}."),
                format!("Иду {san}."),
                format!("А я — {san}."),
            ],
        }
    }

    // ---- advice before the player's move ---------------------------------

    pub fn in_check(self) -> Vec<String> {
        match self {
            Lang::En => strings(&[
                "You're in check! You must protect your king.",
                "Check! Your king is in danger - save him.",
                "Your king is in check. What will you do?",
                "Check! You can move the king, block, or take the attacking piece.",
                "Your king is in check - protect him first.",
                "Attention: check!",
                "Check to your king! Find a defense.",
                "Check! Think about the best way out.",
            ]),
            Lang::Ru => strings(&[
                "Тебе шах! Нужно защитить короля.",
                "Шах! Король в опасности — спасай его.",
                "Твоему королю шах. Что будешь делать?",
                "Шах! Можно уйти королём, закрыться или забрать атакующую фигуру.",
                "Король под шахом — сначала нужно его защитить.",
                "Внимание: шах!",
                "Шах твоему королю! Ищи защиту.",
                "Шах! Подумай, как лучше от него уйти.",
            ]),
        }
    }

    pub fn under_attack(self, kind: Kind, square: &str) -> Vec<String> {
        match self {
            Lang::En => {
                let k = kind.name();
                vec![
                    format!("Careful with your {k} on {square} - it's under attack!"),
                    format!("Your {k} on {square} is in danger!"),
                    format!("Look: I'm attacking your {k} on {square}."),
                    format!("Your {k} on {square} is threatened - protect it or move it."),
                    format!("Look after your {k} on {square}!"),
                    format!("Watch out: your {k} on {square} can be taken."),
                    format!("I think your {k} on {square} is in trouble."),
                    format!("Your {k} on {square} is hanging! How will you save it?"),
                ]
            }
            Lang::Ru => vec![
                format!("Осторожно: {} на {square} под ударом!", your(kind)),
                format!("{} на {square} в опасности!", cap(&your(kind))),
                format!("Смотри: я нападаю на {} на {square}.", your_acc(kind)),
                format!("{} на {square} под угрозой — защити {} или уведи.", cap(&your(kind)), it(kind)),
                format!("Береги {} на {square}!", own_acc(kind)),
                format!("Внимание: {} на {square} могут забрать.", your_acc(kind)),
                format!("Кажется, {} на {square} в беде.", your(kind)),
                format!("{} на {square} висит! Подумай, как {} спасти.", cap(&your(kind)), it(kind)),
            ],
        }
    }

    pub fn mate_in(self, n: i32) -> Vec<String> {
        match self {
            Lang::En => {
                let m = en_in(n);
                vec![
                    format!("You can checkmate me {m}! Can you find it?"),
                    format!("Attention: you have a mate {m}!"),
                    format!("Uh-oh, I think I'm facing mate {m}. Do you see it?"),
                    format!("There's a mate {m} here - try to find it!"),
                    format!("Mate {m}! Look for checks."),
                    format!("My king is in danger: you have mate {m}."),
                ]
            }
            Lang::Ru => {
                let m = ru_in(n);
                vec![
                    format!("Ты можешь поставить мне мат {m}! Найдёшь?"),
                    format!("Внимание: у тебя есть мат {m}!"),
                    format!("Ой-ой, кажется, мне грозит мат {m}. Видишь его?"),
                    format!("Здесь есть мат {m} — попробуй найти!"),
                    format!("Мат {m}! Ищи шахи."),
                    format!("Мой король в опасности: у тебя мат {m}."),
                ]
            }
        }
    }

    pub fn can_win_something(self, me: Gender) -> Vec<String> {
        match self {
            Lang::En => strings(&[
                "I think I made a mistake... Look carefully: can you win something?",
                "Oops, I think I left something hanging. Can you find it?",
                "Look carefully - one of my pieces is badly placed.",
                "It seems one of my pieces can be taken. Do you see which?",
                "You can win material here. Search!",
                "I was too hasty... There's something to grab!",
            ]),
            Lang::Ru => vec![
                format!("Кажется, я {}... Посмотри внимательно: можно что-нибудь выиграть?", me.of("ошибся", "ошиблась")),
                format!("Ой, я, кажется, что-то {}. Найдёшь?", me.of("зевнул", "зевнула")),
                "Посмотри внимательно — у меня что-то плохо стоит.".into(),
                "Похоже, мою фигуру можно забрать. Видишь какую?".into(),
                "Здесь можно выиграть материал. Ищи!".into(),
                format!("Я {}... Есть чем поживиться!", me.of("поторопился", "поторопилась")),
            ],
        }
    }

    pub fn strong_move_exists(self) -> Vec<String> {
        match self {
            Lang::En => strings(&[
                "There's a really strong move here. Try to find it!",
                "Don't hurry: there's an excellent move here.",
                "One move is much stronger than the others. Can you find it?",
                "Look carefully - a strong move is hiding in this position.",
                "Nice position! There's a move here I'd really hate.",
                "Think it over: one move here is far better than the rest.",
            ]),
            Lang::Ru => strings(&[
                "Здесь есть очень сильный ход. Попробуй его найти!",
                "Не спеши: тут есть отличный ход.",
                "Один ход здесь намного сильнее остальных. Найдёшь?",
                "Посмотри внимательно — в позиции спрятан сильный ход.",
                "Хорошая позиция! Здесь есть ход, который мне очень не понравится.",
                "Подумай как следует: один ход тут гораздо лучше других.",
            ]),
        }
    }

    pub fn tip_castle(self) -> Vec<String> {
        match self {
            Lang::En => strings(&[
                "Tip: try castling soon to keep your king safe.",
                "Tip: your king is still in the middle - time to castle.",
                "Tip: castle early and your king will thank you.",
                "Tip: a king in the center is easy to attack. Castling helps.",
                "Tip: don't forget to castle!",
            ]),
            Lang::Ru => strings(&[
                "Совет: сделай рокировку поскорее, чтобы король был в безопасности.",
                "Совет: король всё ещё в центре — пора делать рокировку.",
                "Совет: рокировка пораньше — и король тебе спасибо скажет.",
                "Совет: короля в центре легко атаковать. Рокировка поможет.",
                "Совет: не забудь про рокировку!",
            ]),
        }
    }

    pub fn tip_develop(self) -> Vec<String> {
        match self {
            Lang::En => strings(&[
                "Tip: bring out your knights and bishops - they want to join the game!",
                "Tip: pieces that stay at home don't help. Develop them!",
                "Tip: in the opening, bring out every piece once before moving one twice.",
                "Tip: knights and bishops first, the queen later.",
                "Tip: your pieces are still asleep. Wake them up!",
            ]),
            Lang::Ru => strings(&[
                "Совет: выводи коней и слонов — они тоже хотят играть!",
                "Совет: фигуры, которые стоят дома, не помогают. Выводи их!",
                "Совет: в начале партии старайся не ходить одной фигурой дважды.",
                "Совет: сначала кони и слоны, ферзь — потом.",
                "Совет: твои фигуры ещё спят. Разбуди их!",
            ]),
        }
    }

    pub fn tip_center(self) -> Vec<String> {
        match self {
            Lang::En => strings(&[
                "Tip: try to control the center of the board with your pawns and pieces.",
                "Tip: the squares in the middle are the most valuable. Take them!",
                "Tip: pawns on e4 and d4 give your pieces room.",
                "Tip: whoever holds the center usually has the better game.",
                "Tip: start with the center - pawns and pieces aimed at the middle.",
            ]),
            Lang::Ru => strings(&[
                "Совет: старайся занять центр доски пешками и фигурами.",
                "Совет: клетки в центре — самые ценные. Занимай их!",
                "Совет: пешки на e4 и d4 дают простор твоим фигурам.",
                "Совет: кто держит центр, тот обычно играет лучше.",
                "Совет: начинай с центра — пешки и фигуры смотрят в середину доски.",
            ]),
        }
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

    pub fn fog_button(self, fog: Fog) -> &'static str {
        match fog {
            Fog::Off => self.t("Mode: normal", "Режим: обычный"),
            Fog::Blind => self.t("Mode: blind", "Режим: вслепую"),
            Fog::Flashlight => self.t("Mode: blind + flashlight", "Режим: вслепую с фонариком"),
        }
    }

    pub fn fog_explained(self, fog: Fog) -> &'static str {
        match fog {
            Fog::Off => self.t("Normal mode: all pieces are visible.", "Обычный режим: все фигуры видны."),
            Fog::Blind => self.t(
                "Blind mode: my pieces hide in the shadows. You only see my last move - remember where everything is!",
                "Режим вслепую: мои фигуры прячутся в тени. Ты видишь только мой последний ход — запоминай, где что стоит!",
            ),
            Fog::Flashlight => self.t(
                "Flashlight: the squares your pieces reach light up, and you can see my pieces on them.",
                "Фонарик: клетки, куда достают твои фигуры, подсвечены, и на них видны мои фигуры.",
            ),
        }
    }

    /// `None` when the voice is off.
    pub fn voice_button(self, voice: Option<Gender>) -> &'static str {
        match voice {
            Some(Gender::Female) => self.t("Voice: female", "Голос: женский"),
            Some(Gender::Male) => self.t("Voice: male", "Голос: мужской"),
            None => self.t("Voice: off", "Голос: выкл"),
        }
    }

    pub fn repeat(self) -> &'static str {
        self.t("Repeat", "Повторить")
    }

    pub fn voice_is(self, voice: Gender) -> &'static str {
        match voice {
            Gender::Female => self.t("Now I speak with a female voice.", "Теперь я говорю женским голосом."),
            Gender::Male => self.t("Now I speak with a male voice.", "Теперь я говорю мужским голосом."),
        }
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

    pub fn new_game(self, human: Color, level: u8) -> Vec<String> {
        let desc = self.level_description(level);
        // On a TV the game is played with the remote, not a mouse.
        let tv = cfg!(target_os = "android");
        match self {
            Lang::En => {
                let side = human.name();
                let how = if tv { "Pick a piece with the arrow buttons and press OK." } else { "Click or drag a piece to move." };
                vec![
                    format!("New game! You play {side}, I'm at level {level} ({desc}). {how} Stuck? Press Hint."),
                    format!("Let's play! You have {side}, my level is {level} ({desc}). {how} Need help? There's Hint."),
                    format!("A new game: you're {side}, I'm level {level} ({desc}). {how} Good luck!"),
                    format!("Pieces are set! You play {side}, I play at level {level} ({desc}). {how}"),
                ]
            }
            Lang::Ru => {
                let side = if human == Color::White { "белыми" } else { "чёрными" };
                let how = if tv { "Выбери фигуру стрелками на пульте и нажми OK." } else { "Нажми на фигуру или перетащи её." };
                vec![
                    format!("Новая партия! Ты играешь {side}, я на уровне {level} ({desc}). {how} Не знаешь, как сходить? Нажми «Подсказка»."),
                    format!("Давай сыграем! Ты играешь {side}, мой уровень — {level} ({desc}). {how} Если трудно, есть «Подсказка»."),
                    format!("Начинаем! У тебя {}, я играю на уровне {level} ({desc}). {how} Удачи!", if human == Color::White { "белые" } else { "чёрные" }),
                    format!("Фигуры расставлены! Ты играешь {side}, я — на уровне {level} ({desc}). {how}"),
                ]
            }
        }
    }

    pub fn move_taken_back(self) -> Vec<String> {
        match self {
            Lang::En => strings(&[
                "Move taken back. Have another look!",
                "OK, let's try that again.",
                "Taken back. Take your time this time.",
                "Back we go. What else could you play?",
                "Move undone. Look for a better one!",
                "A second try - look carefully.",
            ]),
            Lang::Ru => strings(&[
                "Ход отменён. Посмотри ещё раз!",
                "Хорошо, давай попробуем ещё раз.",
                "Вернули ход. Теперь не спеши.",
                "Назад! Что ещё можно сыграть?",
                "Ход отменён. Поищи ход получше!",
                "Вторая попытка — смотри внимательно.",
            ]),
        }
    }

    pub fn hint_piece(self, kind: Kind, square: &str) -> Vec<String> {
        match self {
            Lang::En => {
                let k = kind.name();
                vec![
                    format!("Hint: look at your {k} on {square}. (Press Hint again to see the move.)"),
                    format!("Hint: your {k} on {square} has a good move. (Hint again shows it.)"),
                    format!("Hint: think about your {k} on {square}. (Press Hint again for the move.)"),
                    format!("Hint: what can your {k} on {square} do? (Hint again to see.)"),
                    format!("Hint: the move is with your {k} on {square}. (Press Hint again to see it.)"),
                ]
            }
            Lang::Ru => vec![
                format!("Подсказка: посмотри на {} на {square}. (Нажми «Подсказка» ещё раз, чтобы увидеть ход.)", own_acc(kind)),
                format!("Подсказка: у {} {} на {square} есть хороший ход. (Ещё раз «Подсказка» — и я его покажу.)", pg(kind, "твоего", "твоей"), ru_gen(kind)),
                format!("Подсказка: подумай про {} на {square}. (Нажми «Подсказка» ещё раз, чтобы увидеть ход.)", own_acc(kind)),
                format!("Подсказка: что может сделать {} на {square}? (Ещё раз «Подсказка» — покажу.)", your(kind)),
                format!("Подсказка: ходить стоит {} на {square}. (Нажми «Подсказка» ещё раз, чтобы увидеть ход.)", ru_ins(kind)),
            ],
        }
    }

    pub fn hint_move(self, san: &str) -> Vec<String> {
        match self {
            Lang::En => vec![
                format!("Hint: try {san}."),
                format!("Hint: {san} is a good move."),
                format!("Hint: I'd play {san}."),
                format!("Hint: how about {san}?"),
                format!("Hint: look at {san}."),
            ],
            Lang::Ru => vec![
                format!("Подсказка: попробуй {san}."),
                format!("Подсказка: хороший ход — {san}."),
                format!("Подсказка: мой совет — {san}."),
                format!("Подсказка: как насчёт {san}?"),
                format!("Подсказка: присмотрись к ходу {san}."),
            ],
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

    pub fn you_won(self) -> Vec<String> {
        match self {
            Lang::En => strings(&[
                "Checkmate! You won - congratulations! Try a higher level next time?",
                "Checkmate! A brilliant win. Ready for a stronger opponent?",
                "You won! My king has nowhere to go. Well played!",
                "Checkmate! Victory is yours - bravo!",
                "That's mate! You beat me fair and square.",
            ]),
            Lang::Ru => strings(&[
                "Мат! Победа за тобой — поздравляю! Может, попробуешь уровень повыше?",
                "Мат! Блестящая победа. Может, сразимся на уровне посложнее?",
                "Победа твоя! Моему королю некуда деться. Отлично сыграно!",
                "Мат! Победа за тобой — браво!",
                "Это мат! Честная и красивая победа.",
            ]),
        }
    }

    pub fn i_won(self) -> Vec<String> {
        match self {
            Lang::En => strings(&[
                "Checkmate. I won this time - but you can press Undo, or try a lower level. Want a rematch?",
                "Checkmate - this one's mine. Shall we play again?",
                "I won this game. Undo lets you try that last part again!",
                "Mate. Don't be sad - every game teaches something. Rematch?",
                "Checkmate. Next time it'll be your turn to win!",
            ]),
            Lang::Ru => strings(&[
                "Мат. В этот раз победа за мной — но можно нажать «Ход назад» или выбрать уровень пониже. Сыграем ещё?",
                "Мат — эта партия моя. Сыграем ещё раз?",
                "Победа за мной. «Ход назад» поможет переиграть конец партии!",
                "Мат. Не грусти — каждая партия чему-то учит. Реванш?",
                "Мат. В следующий раз победа будет твоей!",
            ]),
        }
    }

    pub fn draw(self, outcome: Outcome) -> Vec<String> {
        let what = self.outcome(outcome);
        match self {
            Lang::En => vec![
                format!("{what}. Well played!"),
                format!("{what}. A fair result!"),
                format!("{what}. Nobody lost - good game!"),
                format!("{what}. A hard-fought game!"),
            ],
            Lang::Ru => vec![
                format!("{what}. Хорошая игра!"),
                format!("{what}. Справедливый результат!"),
                format!("{what}. Никто не проиграл — хорошая партия!"),
                format!("{what}. Упорная была борьба!"),
            ],
        }
    }
}

/// Genitive with "твоего/твоей": "твоего коня" / "твоей ладьи" (only the noun here).
fn ru_gen(kind: Kind) -> &'static str {
    match kind {
        Kind::Pawn => "пешки",
        Kind::Knight => "коня",
        Kind::Bishop => "слона",
        Kind::Rook => "ладьи",
        Kind::Queen => "ферзя",
        Kind::King => "короля",
    }
}

/// Instrumental: "конём", "ладьёй".
fn ru_ins(kind: Kind) -> &'static str {
    match kind {
        Kind::Pawn => "пешкой",
        Kind::Knight => "конём",
        Kind::Bishop => "слоном",
        Kind::Rook => "ладьёй",
        Kind::Queen => "ферзём",
        Kind::King => "королём",
    }
}

fn en_reason(reason: &Reason, realized: bool) -> Vec<String> {
    match reason {
        Reason::AllowsMate(n) => {
            let m = en_in(*n);
            if realized {
                vec![
                    format!("Now I have a checkmate {m}!"),
                    format!("Careful: now I can mate {m}, and I will!"),
                    format!("This move opened the way to mate {m} - and I'll take it."),
                    format!("Now your king is in danger: I have mate {m}."),
                ]
            } else {
                vec![
                    format!("This move gave me a mate {m} - lucky for you I missed it!"),
                    format!("I could have checkmated you {m}, but I missed it."),
                    format!("This move allowed a mate {m}. You got lucky!"),
                    format!("I had a mate {m} here, but I let it slip."),
                ]
            }
        }
        Reason::Hangs { kind, sq, attacker, how, defended } => {
            let (k, s) = (kind.name(), square_name(*sq));
            if *defended {
                return match (attacker, realized) {
                    (Some(a), true) => {
                        let a = a.name();
                        vec![
                            format!("My {a} takes your {k} on {s} - and a {a} is worth less than a {k}."),
                            format!("Giving up my {a} for your {k} on {s} is a good deal for me - so I do it."),
                            format!("My {a} attacks your {k} on {s}, and I'll trade with profit."),
                        ]
                    }
                    (Some(a), false) => {
                        let a = a.name();
                        vec![
                            format!("My {a} could have taken your {k} on {s} - and a {a} is worth less than a {k}."),
                            format!("Trading my {a} for your {k} on {s} would have been a good deal for me."),
                            format!("Your {k} on {s} could be hit by my {a}, a cheaper piece - a bad trade for you."),
                        ]
                    }
                    (None, true) => vec![format!("A cheaper piece of mine takes your {k} on {s}.")],
                    (None, false) => vec![
                        format!("A cheaper piece of mine could have taken your {k} on {s}."),
                        format!("Your {k} on {s} could be won by a cheaper piece of mine."),
                    ],
                };
            }
            let causes = match how {
                Hang::Moved => vec![
                    format!("Your {k} on {s} has no protection"),
                    format!("Your {k} on {s} is left without protection"),
                    format!("Nobody protects your {k} on {s}"),
                    format!("Your {k} on {s} stands alone"),
                ],
                Hang::Left => vec![
                    format!("Your {k} on {s} is still under attack"),
                    format!("Your {k} on {s} was left under attack"),
                    format!("Your {k} on {s} needed rescuing"),
                ],
                Hang::Exposed => vec![
                    format!("Now your {k} on {s} has no protection"),
                    format!("This move left your {k} on {s} unprotected"),
                    format!("After this move nobody guards your {k} on {s}"),
                ],
            };
            let results: &[&str] = if realized {
                &[", and I'm taking advantage.", " - I'm taking it!", ", so I take it.", ", and I grab it."]
            } else {
                &[" - I could have taken it.", ", and I could have grabbed it.", " - lucky for you I didn't take it!", " - I nearly took it."]
            };
            combine(&causes, results)
        }
        Reason::Fork { by, targets: [a, b] } => {
            let (a, b) = (a.name(), b.name());
            match (by, realized) {
                (Some((k, _)), true) => {
                    let k = k.name();
                    vec![
                        format!("This lets my {k} attack your {a} and your {b} at once - watch!"),
                        format!("Here comes a fork: my {k} will hit both your {a} and your {b}."),
                        format!("Now I can attack your {a} and your {b} at the same time - and I will."),
                    ]
                }
                (Some((k, reply)), false) => {
                    let k = k.name();
                    vec![
                        format!("My {k} could have attacked your {a} and your {b} at once with {reply}."),
                        format!("I could have played {reply} and attacked your {a} and your {b} together."),
                        format!("I had {reply} - a fork on your {a} and your {b}."),
                    ]
                }
                (None, true) => vec![format!("Now I have a move that attacks your {a} and your {b} at once - watch!")],
                (None, false) => vec![
                    format!("I had a move attacking your {a} and your {b} at once."),
                    format!("I could have attacked your {a} and your {b} together."),
                ],
            }
        }
        Reason::MissedCapture { kind, sq } => {
            let s = square_name(*sq);
            match kind {
                Some(k) => {
                    let k = k.name();
                    vec![
                        format!("You could have taken my {k} on {s}."),
                        format!("My {k} on {s} was there for the taking."),
                        format!("My {k} on {s} could have been captured."),
                        format!("There was my {k} on {s} - you could have taken it."),
                        format!("There was a chance to take my {k} on {s}."),
                    ]
                }
                None => vec![
                    format!("You could have taken my piece on {s}."),
                    format!("My piece on {s} could have been captured."),
                    format!("There was a chance to take my piece on {s}."),
                ],
            }
        }
        Reason::Threat { reply } => match (reply, realized) {
            (_, true) => strings(&[
                "That gives me a strong reply - watch!",
                "Now I have a strong move, and I'll play it.",
                "This move lets me answer well.",
                "Now my reply will be unpleasant for you.",
            ]),
            (Some(r), false) => vec![
                format!("I had a strong reply: {r}."),
                format!("I could have answered {r}, and you'd be in trouble."),
                format!("{r} would have been unpleasant for you - lucky I didn't play it."),
                format!("After this move I had a strong move, {r}."),
            ],
            (None, false) => strings(&["I had a strong reply.", "I could have answered very unpleasantly."]),
        },
    }
}

fn ru_reason(reason: &Reason, realized: bool, me: Gender) -> Vec<String> {
    let could = me.of("мог", "могла");
    match reason {
        Reason::AllowsMate(n) => {
            let m = ru_in(*n);
            if realized {
                vec![
                    format!("Теперь у меня есть мат {m}!"),
                    format!("Осторожно: теперь я могу поставить мат {m}, и я это сделаю!"),
                    format!("Этот ход открыл дорогу к мату {m} — и я ею воспользуюсь."),
                    format!("Теперь твой король в опасности: у меня мат {m}."),
                ]
            } else {
                let missed = me.of("пропустил", "пропустила");
                vec![
                    format!("После этого хода у меня был мат {m} — повезло, что я его не {}!", me.of("заметил", "заметила")),
                    format!("Я {could} бы поставить тебе мат {m}, но {missed} его."),
                    format!("Этот ход давал мне мат {m}. Тебе повезло!"),
                    format!("Тут у меня появился мат {m}, но я его {}.", me.of("упустил", "упустила")),
                ]
            }
        }
        Reason::Hangs { kind, sq, attacker, how, defended } => {
            let (k, s) = (*kind, square_name(*sq));
            if *defended {
                return match (attacker, realized) {
                    (Some(a), true) => vec![
                        format!("{} забирает {} на {s} — а {} стоит меньше, чем {}.", cap(&my(*a)), your_acc(k), nom(*a), nom(k)),
                        format!("Мне выгодно отдать {} за {} на {s} — так и сделаю.", acc(*a), your_acc(k)),
                        format!("{} нападает на {} на {s}, и размен будет в мою пользу.", cap(&my(*a)), your_acc(k)),
                    ],
                    (Some(a), false) => vec![
                        format!(
                            "{} {} бы забрать {} на {s} — а {} стоит меньше, чем {}.",
                            cap(&my(*a)),
                            pg(*a, "мог", "могла"),
                            your_acc(k),
                            nom(*a),
                            nom(k)
                        ),
                        format!("Мне было бы выгодно отдать {} за {} на {s}.", acc(*a), your_acc(k)),
                        format!("{} на {s} под ударом более дешёвой фигуры — размен был бы в мою пользу.", cap(&your(k))),
                    ],
                    (None, true) => vec![format!("{} на {s} забирает моя фигура подешевле.", cap(&your_acc(k)))],
                    (None, false) => vec![
                        format!("{} на {s} могла бы забрать моя фигура подешевле.", cap(&your_acc(k))),
                        format!("Моя фигура подешевле могла бы забрать {} на {s}.", your_acc(k)),
                    ],
                };
            }
            let left = pg(k, "остался", "осталась");
            let causes = match how {
                Hang::Moved => vec![
                    format!("{} на {s} без защиты", cap(&your(k))),
                    format!("{} на {s} {left} без защиты", cap(&your(k))),
                    format!("Никто не защищает {} на {s}", your_acc(k)),
                    format!("{} на {s} некому защитить", cap(&your_acc(k))),
                ],
                Hang::Left => vec![
                    format!("{} на {s} всё ещё под ударом", cap(&your(k))),
                    format!("{} на {s} так и {left} под ударом", cap(&your(k))),
                    format!("{} на {s} нужно было спасать", cap(&your_acc(k))),
                ],
                Hang::Exposed => vec![
                    format!("Теперь {} на {s} без защиты", your(k)),
                    format!("Этот ход оставил {} на {s} без защиты", your_acc(k)),
                    format!("После этого хода {} на {s} некому защитить", your_acc(k)),
                ],
            };
            let it = it(k);
            let results: Vec<String> = if realized {
                vec![
                    ", и я этим пользуюсь.".into(),
                    " — забираю!".into(),
                    format!(", и я {it} беру."),
                    format!(", так что я {it} забираю."),
                ]
            } else {
                vec![
                    format!(" — я {could} бы {it} забрать."),
                    format!(", и я {could} бы {it} взять."),
                    format!(" — повезло, что я {it} не {}!", me.of("забрал", "забрала")),
                    format!(" — я чуть не {} {it}.", me.of("забрал", "забрала")),
                ]
            };
            combine(&causes, &results.iter().map(String::as_str).collect::<Vec<_>>())
        }
        Reason::Fork { by, targets: [a, b] } => {
            let (a, b) = (your_acc(*a), your_acc(*b));
            match (by, realized) {
                (Some((k, _)), true) => vec![
                    format!("Этот ход позволяет {} напасть сразу на {a} и {b} — смотри!", ru_dat_my(*k)),
                    format!("Сейчас будет вилка: {} нападёт и на {a}, и на {b}.", my(*k)),
                    format!("Теперь я могу атаковать сразу {a} и {b} — так и сделаю."),
                ],
                (Some((k, reply)), false) => {
                    let reply = Lang::Ru.san(reply);
                    vec![
                        format!("{} {} бы напасть сразу на {a} и {b} ходом {reply}.", cap(&my(*k)), pg(*k, "мог", "могла")),
                        format!("Я {could} бы сыграть {reply} и напасть сразу на {a} и {b}."),
                        format!("У меня был ход {reply} — вилка на {a} и {b}."),
                    ]
                }
                (None, true) => vec![format!("Теперь у меня есть ход, который нападает сразу на {a} и {b} — смотри!")],
                (None, false) => vec![
                    format!("У меня был ход, который нападал сразу на {a} и {b}."),
                    format!("Я {could} бы напасть сразу на {a} и {b}."),
                ],
            }
        }
        Reason::MissedCapture { kind, sq } => {
            let s = square_name(*sq);
            match kind {
                Some(k) => vec![
                    format!("Можно было забрать {} на {s}.", my_acc(*k)),
                    format!("{} на {s} так и {} в плен.", cap(&my(*k)), pg(*k, "просился", "просилась")),
                    format!("{} на {s} можно было взять.", cap(&my_acc(*k))),
                    format!("На {s} {} {} — {} можно было забрать.", pg(*k, "стоял", "стояла"), my(*k), it(*k)),
                    format!("Была возможность забрать {} на {s}.", my_acc(*k)),
                ],
                None => vec![
                    format!("Можно было забрать мою фигуру на {s}."),
                    format!("Мою фигуру на {s} можно было взять."),
                    format!("Была возможность забрать мою фигуру на {s}."),
                ],
            }
        }
        Reason::Threat { reply } => match (reply, realized) {
            (_, true) => strings(&[
                "Это дало мне сильный ответ — смотри!",
                "Теперь у меня есть сильный ход, и я его сделаю.",
                "Этот ход позволяет мне хорошо ответить.",
                "Теперь мой ответ будет для тебя неприятным.",
            ]),
            (Some(r), false) => {
                let r = Lang::Ru.san(r);
                vec![
                    format!("У меня был сильный ответ: {r}."),
                    format!("Я {could} бы ответить {r}, и тебе стало бы трудно."),
                    format!("Ход {r} был бы для тебя неприятен — повезло, что я его не {}.", me.of("сыграл", "сыграла")),
                    format!("После этого хода у меня появился сильный ход {r}."),
                ]
            }
            (None, false) => vec!["У меня был сильный ответ.".into(), format!("Я {could} бы ответить очень неприятно.")],
        },
    }
}

/// Dative: "моему коню" / "моей ладье".
fn ru_dat_my(kind: Kind) -> &'static str {
    match kind {
        Kind::Pawn => "моей пешке",
        Kind::Knight => "моему коню",
        Kind::Bishop => "моему слону",
        Kind::Rook => "моей ладье",
        Kind::Queen => "моему ферзю",
        Kind::King => "моему королю",
    }
}

/// Every cause followed by every result: "X has no protection" + " - I take it!".
fn combine(causes: &[String], results: &[&str]) -> Vec<String> {
    causes.iter().flat_map(|c| results.iter().map(move |r| format!("{c}{r}"))).collect()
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
        assert!(Lang::Ru.won_piece(Kind::Rook).contains(&"Отлично, ты забираешь мою ладью!".to_owned()));
        assert!(Lang::Ru.won_piece(Kind::Rook).contains(&"Моя ладья пропала...".to_owned()));
        assert!(Lang::Ru.i_take(Kind::Knight, "c3", "Сxc3").contains(&"Я беру твоего коня на c3 (Сxc3).".to_owned()));
        assert!(Lang::Ru.under_attack(Kind::Queen, "d4").contains(&"Осторожно: твой ферзь на d4 под ударом!".to_owned()));
        assert_eq!(Lang::Ru.mate_in(2)[0], "Ты можешь поставить мне мат в 2 хода! Найдёшь?");
        assert_eq!(Lang::Ru.mate_in(5)[0], "Ты можешь поставить мне мат в 5 ходов! Найдёшь?");
    }

    #[test]
    fn reasons_follow_what_the_computer_does() {
        let hangs = Reason::Hangs { kind: Kind::Rook, sq: 28, attacker: Some(Kind::Pawn), how: Hang::Moved, defended: false };
        let done = Lang::Ru.reason(&hangs, true, Gender::Female);
        assert!(done.contains(&"Твоя ладья на e4 без защиты — забираю!".to_owned()), "{done:?}");
        let could = Lang::Ru.reason(&hangs, false, Gender::Female);
        assert!(could.contains(&"Твоя ладья на e4 осталась без защиты — я могла бы её забрать.".to_owned()), "{could:?}");
        let could = Lang::Ru.reason(&hangs, false, Gender::Male);
        assert!(could.contains(&"Никто не защищает твою ладью на e4 — я мог бы её забрать.".to_owned()), "{could:?}");
        assert_eq!(could.len(), 16);

        let cheaper = Reason::Hangs { kind: Kind::Queen, sq: 28, attacker: Some(Kind::Knight), how: Hang::Moved, defended: true };
        assert!(Lang::Ru.reason(&cheaper, false, Gender::Male)[0].starts_with("Мой конь мог бы забрать твоего ферзя на e4"));
        let fork = Reason::Fork { by: Some((Kind::Knight, "Nc7+".into())), targets: [Kind::King, Kind::Rook] };
        assert!(Lang::Ru.reason(&fork, false, Gender::Female).contains(&"Я могла бы сыграть Кc7+ и напасть сразу на твоего короля и твою ладью.".to_owned()));
    }

    #[test]
    fn every_message_has_variants() {
        for lang in [Lang::En, Lang::Ru] {
            for list in [lang.good(), lang.excellent(Gender::Male), lang.mistake(), lang.blunder(), lang.ok_lead(), lang.i_play("e4")] {
                assert!(list.len() >= 10, "{lang:?}: {list:?}");
            }
        }
    }
}
