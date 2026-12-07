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

/// "твоего коня" / "твоей ладьи" (genitive).
fn your_gen(kind: Kind) -> String {
    format!("{} {}", pg(kind, "твоего", "твоей"), ru_gen(kind))
}

/// "твоему коню" / "твоей ладье" (dative).
fn your_dat(kind: Kind) -> String {
    format!("{} {}", pg(kind, "твоему", "твоей"), ru_dat(kind))
}

/// Dative of the noun: "коню", "ладье".
fn ru_dat(kind: Kind) -> &'static str {
    match kind {
        Kind::Pawn => "пешке",
        Kind::Knight => "коню",
        Kind::Bishop => "слону",
        Kind::Rook => "ладье",
        Kind::Queen => "ферзю",
        Kind::King => "королю",
    }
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
                "Castling! Now your rooks can work together.",
                "Good habit: castle early, play calmly.",
                "Your king is behind a wall of pawns now. Smart!",
                "Castled just in time!",
                "A safe king makes everything easier. Well done!",
            ]),
            Lang::Ru => strings(&[
                "Рокировка — отличный способ спрятать короля!",
                "Король в безопасности, а ладья вступает в игру. Отлично!",
                "Рокировка! Теперь твоему королю спокойнее.",
                "Правильно: рокировка — это и защита короля, и развитие ладьи.",
                "Король спрятался в домик. Молодец!",
                "Хорошая рокировка: король надёжно укрыт.",
                "Рокировка! Теперь твои ладьи могут работать вместе.",
                "Хорошая привычка: рокировка пораньше — и играешь спокойно.",
                "Теперь король за стенкой из пешек. Умно!",
                "Рокировка как раз вовремя!",
                "Когда король в безопасности, играть гораздо легче. Молодец!",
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
                    format!("Well spotted - my {k} was there for the taking."),
                    format!("Hey, that was my {k}! Good move."),
                    format!("One {k} fewer for me. Nicely done!"),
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
                format!("Ловко! {} {} больше нет.", pg(kind, "Моего", "Моей"), ru_gen(kind)),
                format!("Эй, это же {} {} {}! Хороший ход.", pg(kind, "был", "была"), pg(kind, "мой", "моя"), nom(kind)),
                format!("У меня на {} {} меньше. Ловко!", pg(kind, "одного", "одну"), acc(kind)),
            ],
        }
    }

    /// The player took back a piece after the computer captured on that square.
    pub fn took_back(self, got: Kind) -> Vec<String> {
        match self {
            Lang::En => {
                let o = got.name();
                vec![
                    "Right, you take back the material.".to_owned(),
                    format!("You take my {o} in return - we're even again."),
                    "Taking back! The material is equal again.".to_owned(),
                    format!("Tit for tat: you take my {o}."),
                    "That's how it's done: a capture for a capture.".to_owned(),
                    "You get your material back - well done.".to_owned(),
                    "Now we're even.".to_owned(),
                    format!("Right, my {o} had to be taken."),
                    "The exchange is complete - all square.".to_owned(),
                    "Good, you didn't forget to take back.".to_owned(),
                ]
            }
            Lang::Ru => vec![
                "Правильно, ты отыгрываешь материал.".to_owned(),
                format!("Ты забираешь {} в ответ — теперь снова поровну.", my_acc(got)),
                "Ответное взятие! Материал снова равный.".to_owned(),
                format!("Око за око: ты забираешь {}.", my_acc(got)),
                "Так и надо: взятие на взятие.".to_owned(),
                "Ты возвращаешь материал — молодец.".to_owned(),
                "Теперь мы квиты.".to_owned(),
                format!("Правильно, {} нужно было забрать.", my_acc(got)),
                "Размен завершён — всё поровну.".to_owned(),
                "Хорошо, что не забываешь забирать в ответ.".to_owned(),
            ],
        }
    }

    /// The player took `got` with `gave`, which can be taken back: an even trade.
    pub fn exchange(self, gave: Kind, got: Kind) -> Vec<String> {
        match self {
            Lang::En => {
                let (g, o) = (gave.name(), got.name());
                vec![
                    format!("That's an exchange: your {g} for my {o}."),
                    format!("You take my {o}, but your {g} can be taken too - it's a trade."),
                    format!("An even trade: a {g} for a {o}."),
                    format!("A fair deal: your {g} for my {o}."),
                    format!("Pieces come off: your {g} for my {o}."),
                    "An equal exchange. The board gets a little emptier.".to_owned(),
                    "A trade! The material stays equal.".to_owned(),
                    format!("We swap: my {o} for your {g}."),
                    format!("Not a win, but a trade: your {g} for my {o}."),
                    "Pieces are traded. The score hasn't changed.".to_owned(),
                ]
            }
            Lang::Ru => vec![
                format!("Это размен: {} за {}.", your(gave), my_acc(got)),
                format!("Ты забираешь {}, но {} теперь тоже под ударом — это размен.", my_acc(got), your(gave)),
                format!("Равный размен: {} за {}.", nom(gave), acc(got)),
                format!("Честная сделка: {} за {}.", your(gave), my_acc(got)),
                format!("Фигуры меняются: {} за {}.", your(gave), my_acc(got)),
                "Размен на равных. На доске становится посвободнее.".to_owned(),
                "Размен! Материал остаётся равным.".to_owned(),
                format!("Меняемся: {} за {}.", my(got), your_acc(gave)),
                format!("Это не выигрыш, а размен: {} за {}.", your(gave), my_acc(got)),
                "Фигуры разменялись. Счёт по материалу не изменился.".to_owned(),
            ],
        }
    }

    /// The player took `got` with the cheaper `gave`: a good trade even if taken back.
    pub fn good_trade(self, gave: Kind, got: Kind) -> Vec<String> {
        match self {
            Lang::En => {
                let (g, o) = (gave.name(), got.name());
                vec![
                    format!("A good trade: your {g} for my {o}!"),
                    format!("Even if I take back, a {g} for a {o} is a good deal for you."),
                    format!("You give a {g} but get a {o} - that pays off."),
                    format!("Smart: my {o} is worth more than your {g}."),
                    format!("A profitable swap: {g} for {o}."),
                    format!("Your {g} for my {o}? I don't like that deal at all."),
                    "You come out ahead in this trade. Nice!".to_owned(),
                    format!("My {o} costs more than your {g} - well spotted."),
                    "Giving less and taking more - that's how to trade!".to_owned(),
                    format!("Ouch, a {o} for a {g}. Good trade for you."),
                ]
            }
            Lang::Ru => vec![
                format!("Выгодный размен: {} за {}!", your(gave), my_acc(got)),
                format!("Даже если я заберу в ответ, {} за {} — выгодная сделка.", nom(gave), acc(got)),
                format!("Ты отдаёшь {}, но получаешь {} — это выгодно.", acc(gave), acc(got)),
                format!("Умно: {} стоит больше, чем {}.", my(got), your(gave)),
                format!("Выгодный обмен: {} за {}.", nom(gave), acc(got)),
                format!("{} за {}? Мне такая сделка совсем не нравится.", cap(&your(gave)), my_acc(got)),
                "В этом размене ты в выигрыше. Здорово!".to_owned(),
                format!("{} дороже, чем {}, — хорошо подмечено.", cap(&my(got)), your(gave)),
                "Отдать меньше, а забрать больше — так и надо меняться!".to_owned(),
                format!("Ой, {} за {}. Выгодный для тебя размен.", nom(got), acc(gave)),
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
                "Your little pawn grew up!",
                "A promotion! That changes the game.",
                "Hooray, a new piece for you!",
                "That pawn walked all the way and got its reward.",
            ]),
            Lang::Ru => strings(&[
                "Новый ферзь! Молодец.",
                "Пешка дошла до конца доски! Здорово.",
                "Превращение! Теперь ты гораздо сильнее.",
                "Из пешки в ферзи — вот это путь!",
                "Новая фигура на доске. Отлично!",
                "Пешка добралась до последней горизонтали. Браво!",
                "Твоя маленькая пешка выросла!",
                "Превращение! Это меняет всю партию.",
                "Ура, у тебя новая фигура!",
                "Пешка прошла весь путь и получила награду.",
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
                format!("Я бы {} ход {best}", me.of("выбрал", "выбрала")),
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
            (Lang::En, Idea::Check) => strings(&[
                "it gives check",
                "with check, leaving me fewer options",
                "it checks my king and takes the initiative",
                "a check makes me react to you",
                "it attacks my king",
                "checks are forcing moves - I'd have to answer",
                "after a check I have no time for my own plans",
                "it puts my king under fire",
                "a check is always worth a look",
                "then you'd be the one giving orders",
            ]),
            (Lang::Ru, Idea::Check) => strings(&[
                "он объявляет шах",
                "с шахом — так у меня меньше выбора",
                "он ставит шах и перехватывает инициативу",
                "шах заставляет меня отвечать на твои ходы",
                "он нападает на моего короля",
                "на шах обязательно нужно отвечать",
                "после шаха мне некогда думать о своих планах",
                "моему королю пришлось бы несладко",
                "шахи всегда стоит проверять",
                "так ты командуешь на доске",
            ]),
            (Lang::En, Idea::Castle) => strings(&[
                "castling would hide your king",
                "it was time to tuck the king away",
                "after castling the king is safe",
                "castling brings the rook into play too",
                "the king is safer in the corner",
                "castling is the quickest way to safety",
                "a castled king is hard to attack",
                "your king belongs in its little house",
                "castling connects your rooks",
                "first safety, then the attack",
            ]),
            (Lang::Ru, Idea::Castle) => strings(&[
                "рокировка надёжно спрятала бы короля",
                "пора было спрятать короля",
                "после рокировки король в безопасности",
                "рокировка заодно выводит ладью",
                "в углу королю безопаснее",
                "рокировка — самый быстрый путь к безопасности",
                "короля после рокировки трудно атаковать",
                "королю пора в домик",
                "рокировка соединяет ладьи",
                "сначала безопасность, потом атака",
            ]),
            (Lang::En, Idea::Saves { kind, sq }) => {
                let (k, s) = (kind.name(), square_name(*sq));
                vec![
                    format!("it saves your {k} on {s}"),
                    format!("your {k} on {s} is under attack and needs looking after"),
                    format!("it takes care of your {k} on {s}"),
                    format!("then your {k} on {s} would be safe"),
                    format!("it rescues your {k} on {s}"),
                    format!("first you had to save your {k} on {s}"),
                    format!("your {k} on {s} was in danger"),
                    format!("it gets your {k} on {s} out of trouble"),
                    format!("your {k} on {s} needed help"),
                    format!("that way you don't lose your {k} on {s}"),
                ]
            }
            (Lang::Ru, Idea::Saves { kind, sq }) => {
                let (k, s) = (*kind, square_name(*sq));
                vec![
                    format!("он спасает {} на {s}", your_acc(k)),
                    format!("{} на {s} под ударом, о {} стоило позаботиться", your(k), pg(k, "нём", "ней")),
                    format!("так {} на {s} {} бы в безопасности", your(k), pg(k, "был", "была")),
                    format!("он выручает {} на {s}", your_acc(k)),
                    format!("сначала нужно было спасти {} на {s}", your_acc(k)),
                    format!("{} на {s} {} в опасности", your(k), pg(k, "был", "была")),
                    format!("он защищает {} на {s}", your_acc(k)),
                    format!("{} на {s} нужна была помощь", your_dat(k)),
                    format!("так ты не теряешь {} на {s}", your_acc(k)),
                    format!("{} на {s} стоило поберечь", your_acc(k)),
                ]
            }
            (Lang::En, Idea::Attacks { kind, sq }) => {
                let (k, s) = (kind.name(), square_name(*sq));
                vec![
                    format!("it attacks my {k} on {s}"),
                    format!("it goes after my {k} on {s}"),
                    format!("then my {k} on {s} would be in danger"),
                    format!("my {k} on {s} would have to run"),
                    format!("it threatens my {k} on {s}"),
                    format!("my {k} on {s} would be in trouble"),
                    format!("it hits my {k} on {s}"),
                    format!("I'd have to rescue my {k} on {s}"),
                    format!("it targets my {k} on {s}"),
                    format!("my {k} on {s} would come under fire"),
                ]
            }
            (Lang::Ru, Idea::Attacks { kind, sq }) => {
                let (k, s) = (*kind, square_name(*sq));
                vec![
                    format!("он нападает на {} на {s}", my_acc(k)),
                    format!("он атакует {} на {s}", my_acc(k)),
                    format!("так {} на {s} {} бы под ударом", my(k), pg(k, "оказался", "оказалась")),
                    format!("{} на {s} пришлось бы убегать", ru_dat_my(k)),
                    format!("он угрожает {} на {s}", ru_dat_my(k)),
                    format!("{} на {s} {} бы в беду", my(k), pg(k, "попал", "попала")),
                    format!("он бьёт по {} на {s}", ru_dat_my(k)),
                    format!("мне пришлось бы спасать {} на {s}", my_acc(k)),
                    format!("под прицелом {} бы {} на {s}", pg(k, "оказался", "оказалась"), my(k)),
                    format!("{} на {s} пришлось бы защищать", my_acc(k)),
                ]
            }
            (Lang::En, Idea::Develops(kind)) => {
                let k = kind.name();
                vec![
                    format!("it brings your {k} into play"),
                    format!("that way your {k} joins the game sooner"),
                    "in the opening it's important to bring out your pieces".to_owned(),
                    format!("your {k} is still asleep at home"),
                    format!("a developed {k} is a useful {k}"),
                    "pieces that sit at home don't help".to_owned(),
                    format!("your {k} wants to join the game"),
                    format!("it gets your {k} off the back rank"),
                    "more pieces in play means more strength".to_owned(),
                    "first develop, then attack".to_owned(),
                ]
            }
            (Lang::Ru, Idea::Develops(kind)) => {
                let k = *kind;
                vec![
                    format!("он выводит в игру {}", acc(k)),
                    format!("так {} быстрее вступает в игру", nom(k)),
                    "в начале партии важно выводить фигуры".to_owned(),
                    format!("{} всё ещё спит дома", nom(k)),
                    "фигуры, которые стоят дома, не помогают".to_owned(),
                    format!("{} тоже хочет играть", nom(k)),
                    format!("{} {} работать, а не стоять дома", nom(k), pg(k, "должен", "должна")),
                    "чем больше фигур в игре, тем ты сильнее".to_owned(),
                    "сначала развитие, потом атака".to_owned(),
                    format!("пора было разбудить {}", acc(k)),
                ]
            }
            (Lang::En, Idea::Center) => strings(&[
                "it takes the center",
                "that way you hold the center more firmly",
                "the center is the most important place in the opening",
                "pieces in the center control more squares",
                "whoever owns the center usually wins the fight",
                "it claims the middle of the board",
                "from the center your pieces reach everywhere",
                "the middle of the board is the place to be",
                "a strong center gives your pieces room",
                "the center is where the battle happens",
            ]),
            (Lang::Ru, Idea::Center) => strings(&[
                "он занимает центр",
                "так ты крепче держишь центр",
                "центр доски — самое важное место в начале партии",
                "из центра фигуры контролируют больше клеток",
                "кто владеет центром, тот обычно и побеждает",
                "он захватывает середину доски",
                "из центра твои фигуры дотянутся куда угодно",
                "в середине доски — самое интересное",
                "крепкий центр даёт простор фигурам",
                "главная битва идёт за центр",
            ]),
            (Lang::En, Idea::Promotes) => strings(&[
                "it makes a new queen",
                "the pawn becomes a queen",
                "a new queen changes everything",
                "the pawn had reached the end - time to promote",
                "promotion turns a pawn into the strongest piece",
                "a queen is worth nine pawns",
                "the pawn deserved its crown",
                "the road to promotion was open",
                "a promoted pawn is a huge gain",
                "new queen - new chances",
            ]),
            (Lang::Ru, Idea::Promotes) => strings(&[
                "он проводит пешку в ферзи",
                "пешка становится ферзём",
                "новый ферзь меняет всё",
                "пешка дошла до конца — пора превращаться",
                "превращение делает из пешки сильнейшую фигуру",
                "ферзь стоит как девять пешек",
                "пешка заслужила корону",
                "дорога в ферзи была открыта",
                "новый ферзь — огромное преимущество",
                "новый ферзь — новые возможности",
            ]),
        }
    }

    /// What is wrong with the played move itself (a whole sentence).
    pub fn concern(self, concern: Concern) -> Vec<String> {
        match (self, concern) {
            (Lang::En, Concern::EarlyQueen) => strings(&[
                "It's too early for the queen: she's easy to attack.",
                "In the opening it's better to keep the queen safe - I'll chase her around.",
                "Bringing the queen out early rarely helps: knights and bishops first.",
                "The queen is your strongest piece - don't let her get chased around.",
                "If the queen comes out early, I'll gain time attacking her.",
                "Knights and bishops should go first; the queen will have her turn.",
                "An early queen often has to run back home.",
                "The queen is too valuable to send out alone.",
                "Let the smaller pieces prepare the way for the queen.",
                "I'll bring out my pieces while attacking your queen.",
            ]),
            (Lang::Ru, Concern::EarlyQueen) => strings(&[
                "Ферзя рано выводить: его легко атаковать.",
                "В начале партии ферзя лучше беречь — я буду его гонять.",
                "Ранний выход ферзя редко помогает: сначала кони и слоны.",
                "Ферзь — самая сильная фигура, не давай его гонять.",
                "Если ферзь выйдет рано, я выиграю время, нападая на него.",
                "Сначала кони и слоны, у ферзя будет своё время.",
                "Рано вышедшему ферзю часто приходится возвращаться домой.",
                "Ферзь слишком ценный, чтобы отправлять его одного.",
                "Пусть сначала лёгкие фигуры подготовят дорогу ферзю.",
                "Я буду выводить фигуры и заодно нападать на твоего ферзя.",
            ]),
            (Lang::En, Concern::KingWalk) => strings(&[
                "Better to castle than to walk the king around.",
                "Moving the king takes away the right to castle.",
                "In the opening the king is better off staying home.",
                "Your king is safest at home or after castling.",
                "A walking king is an easy target.",
                "Kings don't like to travel in the opening.",
                "While there are many pieces on the board, the king should hide.",
                "Without castling your rook stays stuck in the corner.",
                "Every king step now is a step toward danger.",
                "Keep the king safe - castle instead.",
            ]),
            (Lang::Ru, Concern::KingWalk) => strings(&[
                "Королю лучше сделать рокировку, чем гулять самому.",
                "Ход королём лишает права на рокировку.",
                "В начале партии королю лучше сидеть дома.",
                "Королю безопаснее дома или после рокировки.",
                "Гуляющий король — лёгкая мишень.",
                "Короли не любят путешествовать в начале партии.",
                "Пока на доске много фигур, королю лучше прятаться.",
                "Без рокировки ладья застрянет в углу.",
                "Каждый шаг короля сейчас — шаг к опасности.",
                "Береги короля — лучше сделай рокировку.",
            ]),
            (Lang::En, Concern::RookPawn) => strings(&[
                "Edge pawn moves do little in the opening.",
                "An edge pawn isn't the most useful move early on.",
                "In the opening the center matters more than the edges.",
                "The edge pawns can wait - the center matters more.",
                "A pawn on the edge controls only one square.",
                "Moves on the edge of the board are slow.",
                "That pawn move doesn't help your pieces come out.",
                "Edge pawns are better saved for later.",
                "In the opening every move counts - don't waste one on the edge.",
                "The fight is in the center, not on the side.",
            ]),
            (Lang::Ru, Concern::RookPawn) => strings(&[
                "Ходы крайними пешками в начале партии мало что дают.",
                "Крайняя пешка — не самый полезный ход в начале.",
                "В начале важнее центр, а не края доски.",
                "Крайние пешки подождут — центр важнее.",
                "Крайняя пешка бьёт только одну клетку.",
                "Ходы на краю доски — медленные.",
                "Этот ход пешкой не помогает выводить фигуры.",
                "Крайние пешки лучше приберечь на потом.",
                "В начале каждый ход на счету — не трать его на край доски.",
                "Борьба идёт в центре, а не сбоку.",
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
                format!("You could have won right here with {best}!"),
                format!("My king got away! {best} was mating."),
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
                format!("Можно было победить прямо сейчас — ходом {best}!"),
                format!("Мой король ускользнул! Ход {best} вёл к мату."),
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
                format!("My king needs a safe home: {san}."),
                format!("{san} - my king is safe now."),
                format!("I'll castle: {san}."),
                format!("Safety first: {san}."),
                format!("My rook joins the game: {san}."),
            ],
            Lang::Ru => vec![
                format!("Я делаю рокировку ({san})."),
                format!("Прячу короля: {san}."),
                format!("Рокировка! ({san})"),
                format!("Мой король уходит в безопасное место: {san}."),
                format!("Пора и мне сделать рокировку: {san}."),
                format!("Моему королю нужен надёжный домик: {san}."),
                format!("{san} — теперь мой король в безопасности."),
                format!("Сделаю-ка рокировку: {san}."),
                format!("Безопасность прежде всего: {san}."),
                format!("Моя ладья вступает в игру: {san}."),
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
                    format!("I won't say no to your {k} on {square}: {san}."),
                    format!("Thank you for the {k}! {san}."),
                    format!("{san} - goodbye, {k} on {square}."),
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
                format!("От {} на {square} не откажусь: {san}.", your_gen(kind)),
                format!("Спасибо за {}! {san}.", acc(kind)),
                format!("{san} — прощай, {} на {square}.", nom(kind)),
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
                format!("{san}. Your king is in check!"),
                format!("I attack your king: {san}."),
                format!("Here's a check for you: {san}."),
                format!("{san} - your king has to do something!"),
            ],
            Lang::Ru => vec![
                format!("{san} — шах!"),
                format!("Шах! {san}."),
                format!("{san}, и это шах."),
                format!("Внимание, шах: {san}."),
                format!("Мой ход {san} — шах твоему королю!"),
                format!("Шах! Мой ход: {san}."),
                format!("{san}. Твоему королю шах!"),
                format!("Нападаю на твоего короля: {san}."),
                format!("А вот тебе шах: {san}."),
                format!("{san} — королю придётся что-то делать!"),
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
                    format!("You can win the game {m}. Look carefully!"),
                    format!("A chance to finish the game {m}! Start with a check."),
                    format!("Oh no, my king is trapped: mate {m} is possible."),
                    format!("Find the mate {m} and the game is yours!"),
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
                    format!("Ты можешь выиграть партию {m}. Смотри внимательно!"),
                    format!("Есть шанс закончить партию {m}! Начни с шаха."),
                    format!("Ой, мой король в ловушке: возможен мат {m}."),
                    format!("Найди мат {m} — и победа твоя!"),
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
                "My last move wasn't great. Can you punish it?",
                "Something of mine is unprotected. Find it!",
                "There's a free present on the board for you.",
                "Check every capture - one of them is very good.",
            ]),
            Lang::Ru => vec![
                format!("Кажется, я {}... Посмотри внимательно: можно что-нибудь выиграть?", me.of("ошибся", "ошиблась")),
                format!("Ой, я, кажется, что-то {}. Найдёшь?", me.of("зевнул", "зевнула")),
                "Посмотри внимательно — у меня что-то плохо стоит.".into(),
                "Похоже, мою фигуру можно забрать. Видишь какую?".into(),
                "Здесь можно выиграть материал. Ищи!".into(),
                format!("Я {}... Есть чем поживиться!", me.of("поторопился", "поторопилась")),
                "Мой последний ход был не лучшим. Сможешь меня наказать?".into(),
                "Что-то у меня осталось без защиты. Найди!".into(),
                "На доске для тебя лежит подарок.".into(),
                "Проверь все взятия — одно из них очень хорошее.".into(),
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
                "A great chance is hiding here. Look for it!",
                "I'm a little worried - you have a strong move.",
                "Check, capture, attack: one of them is very strong here.",
                "Take your time - this is a moment to find something special.",
            ]),
            Lang::Ru => strings(&[
                "Здесь есть очень сильный ход. Попробуй его найти!",
                "Не спеши: тут есть отличный ход.",
                "Один ход здесь намного сильнее остальных. Найдёшь?",
                "Посмотри внимательно — в позиции спрятан сильный ход.",
                "Хорошая позиция! Здесь есть ход, который мне очень не понравится.",
                "Подумай как следует: один ход тут гораздо лучше других.",
                "Здесь спрятана отличная возможность. Ищи!",
                "Мне немного тревожно — у тебя есть сильный ход.",
                "Шах, взятие, нападение — что-то из этого здесь очень сильно.",
                "Не торопись — сейчас самое время найти что-то особенное.",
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
                "Tip: clear the squares between king and rook, then castle.",
                "Tip: castling is the only move where two pieces move at once.",
                "Tip: strong players usually castle in the first ten moves.",
                "Tip: after castling, your rooks can see each other.",
                "Tip: hide the king first, then go on the attack.",
            ]),
            Lang::Ru => strings(&[
                "Совет: сделай рокировку поскорее, чтобы король был в безопасности.",
                "Совет: король всё ещё в центре — пора делать рокировку.",
                "Совет: рокировка пораньше — и король тебе спасибо скажет.",
                "Совет: короля в центре легко атаковать. Рокировка поможет.",
                "Совет: не забудь про рокировку!",
                "Совет: освободи клетки между королём и ладьёй и делай рокировку.",
                "Совет: рокировка — единственный ход, когда ходят сразу две фигуры.",
                "Совет: сильные шахматисты обычно делают рокировку в первые десять ходов.",
                "Совет: после рокировки ладьи видят друг друга.",
                "Совет: сначала спрячь короля, а потом атакуй.",
            ]),
        }
    }

    pub fn tip_develop(self) -> Vec<String> {
        match self {
            Lang::En => strings(&[
                "Tip: bring out your knights and bishops - they want to join the game!",
                "Tip: pieces that stay at home don't help. Develop them!",
                "Tip: in the opening, try not to move the same piece twice.",
                "Tip: knights and bishops first, the queen later.",
                "Tip: your pieces are still asleep. Wake them up!",
                "Tip: knights love the squares f3, c3, f6 and c6.",
                "Tip: every move in the opening should bring a new piece into play.",
                "Tip: the more pieces you develop, the stronger your attack.",
                "Tip: bishops like open diagonals - give them room.",
                "Tip: count your pieces still at home - fewer is better.",
            ]),
            Lang::Ru => strings(&[
                "Совет: выводи коней и слонов — они тоже хотят играть!",
                "Совет: фигуры, которые стоят дома, не помогают. Выводи их!",
                "Совет: в начале партии старайся не ходить одной фигурой дважды.",
                "Совет: сначала кони и слоны, ферзь — потом.",
                "Совет: твои фигуры ещё спят. Разбуди их!",
                "Совет: коням нравятся клетки f3, c3, f6 и c6.",
                "Совет: каждый ход в начале партии должен выводить новую фигуру.",
                "Совет: чем больше фигур выведено, тем сильнее атака.",
                "Совет: слоны любят открытые диагонали — дай им простор.",
                "Совет: посчитай, сколько фигур ещё стоит дома, — чем меньше, тем лучше.",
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
                "Tip: a knight in the center attacks eight squares, on the edge only two to four.",
                "Tip: a good first move is a pawn to the center.",
                "Tip: from the center your pieces can quickly go anywhere.",
                "Tip: the four squares in the middle are the key to the board.",
                "Tip: think about the center before every move in the opening.",
            ]),
            Lang::Ru => strings(&[
                "Совет: старайся занять центр доски пешками и фигурами.",
                "Совет: клетки в центре — самые ценные. Занимай их!",
                "Совет: пешки на e4 и d4 дают простор твоим фигурам.",
                "Совет: кто держит центр, тот обычно играет лучше.",
                "Совет: начинай с центра — пешки и фигуры смотрят в середину доски.",
                "Совет: конь в центре бьёт восемь клеток, а на краю — от двух до четырёх.",
                "Совет: хороший первый ход — пешкой в центр.",
                "Совет: из центра фигуры быстро попадут куда угодно.",
                "Совет: четыре клетки в середине — ключ ко всей доске.",
                "Совет: в начале партии перед каждым ходом думай о центре.",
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
                    format!("Ready? You're {side}, and I'm at level {level} ({desc}). {how} Have fun!"),
                    format!("A fresh board! {side} is yours, my level is {level} ({desc}). {how}"),
                    format!("Here we go: you play {side}, I'm level {level} ({desc}). {how} Hint is there if you need it."),
                    format!("Let's begin! You have the {side} pieces, I play at level {level} ({desc}). {how}"),
                    format!("New game, new chances! You're {side}, I'm level {level} ({desc}). {how}"),
                    format!("Time to play! You command {side}, I'm at level {level} ({desc}). {how} Think before each move!"),
                ]
            }
            Lang::Ru => {
                let side = if human == Color::White { "белыми" } else { "чёрными" };
                let pieces = if human == Color::White { "белые" } else { "чёрные" };
                let how = if tv { "Выбери фигуру стрелками на пульте и нажми OK." } else { "Нажми на фигуру или перетащи её." };
                vec![
                    format!("Новая партия! Ты играешь {side}, я на уровне {level} ({desc}). {how} Не знаешь, как сходить? Нажми «Подсказка»."),
                    format!("Давай сыграем! Ты играешь {side}, мой уровень — {level} ({desc}). {how} Если трудно, есть «Подсказка»."),
                    format!("Начинаем! У тебя {pieces}, я играю на уровне {level} ({desc}). {how} Удачи!"),
                    format!("Фигуры расставлены! Ты играешь {side}, я — на уровне {level} ({desc}). {how}"),
                    format!("Ну что, начнём? Ты играешь {side}, я на уровне {level} ({desc}). {how} Приятной игры!"),
                    format!("Новая доска! {} твои, мой уровень — {level} ({desc}). {how}", cap(pieces)),
                    format!("Поехали: ты играешь {side}, я на уровне {level} ({desc}). {how} Если что, есть «Подсказка»."),
                    format!("Начнём! У тебя {pieces} фигуры, я играю на уровне {level} ({desc}). {how}"),
                    format!("Новая партия — новые возможности! Ты играешь {side}, я на уровне {level} ({desc}). {how}"),
                    format!("Время играть! Ты командуешь {side}, я на уровне {level} ({desc}). {how} Думай перед каждым ходом!"),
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
                "No problem, the move is back. Think again!",
                "Rewind! What's the best move here?",
                "Taken back. Check what my pieces attack first.",
                "Let's pretend that never happened. Your move!",
            ]),
            Lang::Ru => strings(&[
                "Ход отменён. Посмотри ещё раз!",
                "Хорошо, давай попробуем ещё раз.",
                "Вернули ход. Теперь не спеши.",
                "Назад! Что ещё можно сыграть?",
                "Ход отменён. Поищи ход получше!",
                "Вторая попытка — смотри внимательно.",
                "Не беда, ход вернули. Подумай ещё!",
                "Перемотали назад! Какой ход здесь лучший?",
                "Ход отменён. Сначала посмотри, что бьют мои фигуры.",
                "Сделаем вид, что этого не было. Твой ход!",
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
                    format!("Hint: your {k} on {square} is the hero of this move. (Hint again shows where.)"),
                    format!("Hint: try moving your {k} on {square}. (Press Hint again for the exact move.)"),
                    format!("Hint: where can your {k} on {square} go? (Hint again to see.)"),
                    format!("Hint: start with your {k} on {square}. (Press Hint again to see the move.)"),
                    format!("Hint: your {k} on {square} wants to move. (Hint again shows where.)"),
                ]
            }
            Lang::Ru => {
                let (y, ya, ys) = (your(kind), own_acc(kind), ru_ins(kind));
                vec![
                    format!("Подсказка: посмотри на {ya} на {square}. (Нажми «Подсказка» ещё раз, чтобы увидеть ход.)"),
                    format!("Подсказка: у {} на {square} есть хороший ход. (Ещё раз «Подсказка» — и я его покажу.)", your_gen(kind)),
                    format!("Подсказка: подумай про {ya} на {square}. (Нажми «Подсказка» ещё раз, чтобы увидеть ход.)"),
                    format!("Подсказка: что может сделать {y} на {square}? (Ещё раз «Подсказка» — покажу.)"),
                    format!("Подсказка: ходить стоит {ys} на {square}. (Нажми «Подсказка» ещё раз, чтобы увидеть ход.)"),
                    format!("Подсказка: главный герой этого хода — {y} на {square}. (Ещё раз «Подсказка» — покажу куда.)"),
                    format!("Подсказка: попробуй сходить {ys} на {square}. (Нажми «Подсказка» ещё раз, чтобы увидеть точный ход.)"),
                    format!("Подсказка: куда может пойти {y} на {square}? (Ещё раз «Подсказка» — покажу.)"),
                    format!("Подсказка: начни с {} на {square}. (Нажми «Подсказка» ещё раз, чтобы увидеть ход.)", your_gen(kind)),
                    format!("Подсказка: {y} на {square} хочет сходить. (Ещё раз «Подсказка» — покажу куда.)"),
                ]
            }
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
                format!("Hint: {san} looks strong."),
                format!("Hint: my advice is {san}."),
                format!("Hint: play {san} and see what happens."),
                format!("Hint: the best move is {san}."),
                format!("Hint: {san}. Can you see why?"),
            ],
            Lang::Ru => vec![
                format!("Подсказка: попробуй {san}."),
                format!("Подсказка: хороший ход — {san}."),
                format!("Подсказка: мой совет — {san}."),
                format!("Подсказка: как насчёт {san}?"),
                format!("Подсказка: присмотрись к ходу {san}."),
                format!("Подсказка: ход {san} выглядит сильным."),
                format!("Подсказка: советую {san}."),
                format!("Подсказка: сыграй {san} и посмотри, что будет."),
                format!("Подсказка: лучший ход — {san}."),
                format!("Подсказка: {san}. Понимаешь почему?"),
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
                "Checkmate! A brilliant win. Shall we try a harder level?",
                "You won! My king has nowhere to go. Well played!",
                "Checkmate! Victory is yours - bravo!",
                "That's mate! You beat me fair and square.",
                "Checkmate! I'm impressed. Rematch?",
                "You won this game! Your king is the real king of the board.",
                "Mate! That was a beautiful finish.",
                "Victory! Every move counted. Well done!",
                "Checkmate! You're getting stronger every game.",
            ]),
            Lang::Ru => strings(&[
                "Мат! Победа за тобой — поздравляю! Может, попробуешь уровень повыше?",
                "Мат! Блестящая победа. Может, сразимся на уровне посложнее?",
                "Победа твоя! Моему королю некуда деться. Отлично сыграно!",
                "Мат! Победа за тобой — браво!",
                "Это мат! Честная и красивая победа.",
                "Мат! Впечатляет. Сыграем ещё?",
                "Эта партия твоя! Твой король — настоящий король доски.",
                "Мат! Красивое завершение партии.",
                "Победа! Каждый ход был на своём месте. Молодец!",
                "Мат! С каждой партией ты играешь всё сильнее.",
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
                "Mate. You fought well! Want to try a lower level?",
                "This game is mine, but you'll get me next time.",
                "Checkmate. Look back at the moves - what would you change?",
                "I won, but it was a good game. Play again?",
                "Mate. Even champions lose games - let's play another!",
            ]),
            Lang::Ru => strings(&[
                "Мат. В этот раз победа за мной — но можно нажать «Ход назад» или выбрать уровень пониже. Сыграем ещё?",
                "Мат — эта партия моя. Сыграем ещё раз?",
                "Победа за мной. «Ход назад» поможет переиграть конец партии!",
                "Мат. Не грусти — каждая партия чему-то учит. Реванш?",
                "Мат. В следующий раз победа будет твоей!",
                "Мат. Сражение было хорошим! Попробуем уровень пониже?",
                "Эта партия моя, но в следующий раз удача может быть на твоей стороне.",
                "Мат. Посмотри на ходы — что можно было сыграть иначе?",
                "Победа за мной, но партия была хорошая. Ещё одну?",
                "Мат. Даже чемпионы проигрывают — давай сыграем ещё!",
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
                format!("{what}. Friendship wins!"),
                format!("{what}. We're equally strong today."),
                format!("{what}. Shall we play a deciding game?"),
                format!("{what}. Not bad at all!"),
                format!("{what}. A peaceful ending."),
                format!("{what}. Next time someone will win!"),
            ],
            Lang::Ru => vec![
                format!("{what}. Хорошая игра!"),
                format!("{what}. Справедливый результат!"),
                format!("{what}. Никто не проиграл — хорошая партия!"),
                format!("{what}. Упорная была борьба!"),
                format!("{what}. Победила дружба!"),
                format!("{what}. Сегодня мы равны по силе."),
                format!("{what}. Сыграем решающую партию?"),
                format!("{what}. Совсем неплохо!"),
                format!("{what}. Мирный финал."),
                format!("{what}. В следующий раз кто-нибудь победит!"),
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
                    format!("Uh-oh: there's a mate {m} for me now!"),
                    format!("Your king is trapped - mate {m} is coming."),
                    format!("This lets me checkmate {m}. Watch!"),
                    format!("Now I can finish the game {m}."),
                    format!("Your king lost its defense - mate {m}!"),
                    format!("Careful, your king is in big danger: mate {m}."),
                ]
            } else {
                vec![
                    format!("This move gave me a mate {m} - lucky for you I missed it!"),
                    format!("I could have checkmated you {m}, but I missed it."),
                    format!("This move allowed a mate {m}. You got lucky!"),
                    format!("I had a mate {m} here, but I let it slip."),
                    format!("There was a mate {m} for me, but I didn't see it."),
                    format!("Phew, you got away: I had mate {m}."),
                    format!("Your king was in danger - I had mate {m}."),
                    format!("This move left your king open to mate {m}."),
                    format!("I missed a mate {m} here!"),
                    format!("Lucky for you: mate {m} was possible."),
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
                            format!("Your {k} on {s} is protected, but my {a} is cheaper - I take it."),
                            format!("Protection doesn't help: my {a} for your {k} on {s} is a good trade for me."),
                            format!("I'll give my {a} for your {k} on {s} - a {k} is worth more."),
                            format!("Even protected, your {k} on {s} can't be saved: my {a} is cheaper."),
                            format!("A bargain: my {a} for your {k} on {s}."),
                            format!("My {a} is cheaper than your {k} on {s}, so I take it."),
                            format!("A {a} for a {k}? I'll take that deal on {s}."),
                        ]
                    }
                    (Some(a), false) => {
                        let a = a.name();
                        vec![
                            format!("My {a} could have taken your {k} on {s} - and a {a} is worth less than a {k}."),
                            format!("Trading my {a} for your {k} on {s} would have been a good deal for me."),
                            format!("Your {k} on {s} could be hit by my {a}, a cheaper piece - a bad trade for you."),
                            format!("Your {k} on {s} was protected, but my {a} is cheaper - I could have taken it."),
                            format!("Protection wouldn't help: my {a} for your {k} on {s} was a good trade for me."),
                            format!("I could have given my {a} for your {k} on {s}, and that would pay off."),
                            format!("Even protected, your {k} on {s} couldn't be saved: my {a} is cheaper."),
                            format!("A bargain was close: my {a} for your {k} on {s}."),
                            format!("My {a} is cheaper than your {k} on {s} - I nearly took it."),
                            format!("A {a} for a {k} on {s} would have been a good deal for me."),
                        ]
                    }
                    (None, true) => vec![
                        format!("A cheaper piece of mine takes your {k} on {s}."),
                        format!("Your {k} on {s} is protected, but I take it with a cheaper piece."),
                        format!("I give a cheaper piece for your {k} on {s}."),
                        format!("Protection doesn't help your {k} on {s}: my piece is cheaper."),
                        format!("Your {k} on {s} is worth more than my piece that takes it."),
                    ],
                    (None, false) => vec![
                        format!("A cheaper piece of mine could have taken your {k} on {s}."),
                        format!("Your {k} on {s} could be won by a cheaper piece of mine."),
                        format!("I could have given a cheaper piece for your {k} on {s}."),
                        format!("Protection wouldn't have saved your {k} on {s}: my piece is cheaper."),
                        format!("Your {k} on {s} was worth more than my piece attacking it."),
                    ],
                };
            }
            let causes = match how {
                Hang::Moved => vec![
                    format!("Your {k} on {s} has no protection"),
                    format!("Your {k} on {s} is left without protection"),
                    format!("Nobody protects your {k} on {s}"),
                    format!("Your {k} on {s} stands alone"),
                    format!("Your {k} on {s} has nobody looking after it"),
                ],
                Hang::Left => vec![
                    format!("Your {k} on {s} is still under attack"),
                    format!("Your {k} on {s} was left under attack"),
                    format!("Your {k} on {s} needed rescuing"),
                    format!("Your {k} on {s} stayed in danger"),
                    format!("Nobody saved your {k} on {s}"),
                ],
                Hang::Exposed => vec![
                    format!("Now your {k} on {s} has no protection"),
                    format!("This move left your {k} on {s} unprotected"),
                    format!("After this move nobody guards your {k} on {s}"),
                    format!("Your {k} on {s} lost its protector"),
                    format!("Now nothing defends your {k} on {s}"),
                ],
            };
            let results: &[&str] = if realized {
                &[
                    ", and I'm taking advantage.",
                    " - I'm taking it!",
                    ", so I take it.",
                    ", and I grab it.",
                    " - thank you, I'll take it!",
                    ", and I'm not going to miss that.",
                ]
            } else {
                &[
                    " - I could have taken it.",
                    ", and I could have grabbed it.",
                    " - lucky for you I didn't take it!",
                    " - I nearly took it.",
                    ", but I didn't notice.",
                    " - I could have captured it, but I missed my chance.",
                ]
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
                        format!("Fork! My {k} will attack your {a} and your {b} together."),
                        format!("My {k} is about to hit two targets: your {a} and your {b}."),
                        format!("Watch out: my {k} can attack your {a} and your {b} with one move - and it will."),
                        format!("One move of my {k}, and both your {a} and your {b} are under attack."),
                        format!("Your {a} and your {b} are about to be attacked by my {k} at once."),
                    ]
                }
                (Some((k, reply)), false) => {
                    let k = k.name();
                    vec![
                        format!("My {k} could have attacked your {a} and your {b} at once with {reply}."),
                        format!("I could have played {reply} and attacked your {a} and your {b} together."),
                        format!("I had {reply} - a fork on your {a} and your {b}."),
                        format!("With {reply} my {k} would have hit your {a} and your {b} together."),
                        format!("{reply} was a fork on your {a} and your {b} - I missed it."),
                        format!("My {k} could have forked your {a} and your {b} with {reply}."),
                        format!("Lucky for you: {reply} attacked your {a} and your {b} at once."),
                        format!("I had a double attack: {reply}, on your {a} and your {b}."),
                    ]
                }
                (None, true) => vec![
                    format!("Now I have a move that attacks your {a} and your {b} at once - watch!"),
                    format!("Fork! I'm attacking your {a} and your {b} at once."),
                    format!("Two targets for me: your {a} and your {b}."),
                    format!("Now one move of mine attacks both your {a} and your {b}."),
                    format!("Watch out: a double attack on your {a} and your {b} is coming."),
                ],
                (None, false) => vec![
                    format!("I had a move attacking your {a} and your {b} at once."),
                    format!("I could have attacked your {a} and your {b} together."),
                    format!("Lucky for you: I could have hit your {a} and your {b} together."),
                    format!("I had a double attack on your {a} and your {b}."),
                    format!("One move of mine could have attacked both your {a} and your {b}."),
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
                        format!("My {k} on {s} was waiting to be taken."),
                        format!("Look: my {k} on {s} could have been yours."),
                        format!("Taking my {k} on {s} was the thing to do."),
                        format!("My {k} on {s} was an easy catch."),
                        format!("You could have won my {k} on {s}."),
                    ]
                }
                None => vec![
                    format!("You could have taken my piece on {s}."),
                    format!("My piece on {s} could have been captured."),
                    format!("There was a chance to take my piece on {s}."),
                    format!("My piece on {s} was free to take."),
                    format!("Look: my piece on {s} could have been yours."),
                    format!("Taking my piece on {s} was the thing to do."),
                ],
            }
        }
        Reason::Threat { reply } => match (reply, realized) {
            (_, true) => strings(&[
                "That gives me a strong reply - watch!",
                "Now I have a strong move, and I'll play it.",
                "This move lets me answer well.",
                "Now my reply will be unpleasant for you.",
                "Now it's my turn to attack - watch.",
                "This gives me a nice opportunity.",
                "I have a good answer to that.",
                "Now I can strike back.",
            ]),
            (Some(r), false) => vec![
                format!("I had a strong reply: {r}."),
                format!("I could have answered {r}, and you'd be in trouble."),
                format!("{r} would have been unpleasant for you - lucky I didn't play it."),
                format!("After this move I had a strong move, {r}."),
                format!("{r} was a strong answer for me, but I didn't play it."),
                format!("I had {r}, and it would have been hard for you."),
                format!("After this move {r} was very good for me."),
                format!("Lucky for you I didn't find {r}."),
            ],
            (None, false) => strings(&[
                "I had a strong reply.",
                "I could have answered very unpleasantly.",
                "I had a very good answer.",
                "That move gave me a chance, but I missed it.",
                "This move let me strike back - but I didn't.",
            ]),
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
                    format!("Ой-ой: теперь у меня есть мат {m}!"),
                    format!("Твой король в ловушке — будет мат {m}."),
                    format!("Этот ход позволяет мне поставить мат {m}. Смотри!"),
                    format!("Теперь я могу закончить партию {m}."),
                    format!("Твой король остался без защиты — мат {m}!"),
                    format!("Осторожно, твоему королю грозит большая опасность: мат {m}."),
                ]
            } else {
                vec![
                    format!("После этого хода у меня был мат {m} — повезло, что я его не {}!", me.of("заметил", "заметила")),
                    format!("Я {could} бы поставить тебе мат {m}, но {} его.", me.of("пропустил", "пропустила")),
                    format!("Этот ход давал мне мат {m}. Тебе повезло!"),
                    format!("Тут у меня появился мат {m}, но я его {}.", me.of("упустил", "упустила")),
                    format!("У меня был мат {m}, но я его не {}.", me.of("увидел", "увидела")),
                    format!("Фух, тебе повезло: у меня был мат {m}."),
                    format!("Твой король был в опасности — у меня был мат {m}."),
                    format!("Этот ход открыл твоего короля для мата {m}."),
                    format!("Я {} здесь мат {m}!", me.of("пропустил", "пропустила")),
                    format!("Тебе повезло: был возможен мат {m}."),
                ]
            }
        }
        Reason::Hangs { kind, sq, attacker, how, defended } => {
            let (k, s) = (*kind, square_name(*sq));
            let it = it(k);
            let guarded = pg(k, "защищён", "защищена");
            if *defended {
                return match (attacker, realized) {
                    (Some(a), true) => {
                        let a = *a;
                        vec![
                            format!("{} забирает {} на {s} — а {} стоит меньше, чем {}.", cap(&my(a)), your_acc(k), nom(a), nom(k)),
                            format!("Мне выгодно отдать {} за {} на {s} — так и сделаю.", acc(a), your_acc(k)),
                            format!("{} нападает на {} на {s}, и размен будет в мою пользу.", cap(&my(a)), your_acc(k)),
                            format!("{} на {s} {guarded}, но {} дешевле — забираю.", cap(&your(k)), my(a)),
                            format!("Защита не помогает: {} за {} на {s} — выгодный для меня обмен.", acc(a), your_acc(k)),
                            format!("Отдам {} за {} на {s} — это выгодно.", acc(a), your_acc(k)),
                            format!("Даже под защитой {} на {s} не спасти: {} дешевле.", your_acc(k), my(a)),
                            format!("Выгодная сделка: {} за {} на {s}.", my(a), your_acc(k)),
                            format!("{} дешевле, чем {} на {s}, поэтому я {it} забираю.", cap(&my(a)), your(k)),
                            format!("{} за {}? Такой обмен на {s} мне нравится.", cap(nom(a)), acc(k)),
                        ]
                    }
                    (Some(a), false) => {
                        let a = *a;
                        vec![
                            format!(
                                "{} {} бы забрать {} на {s} — а {} стоит меньше, чем {}.",
                                cap(&my(a)),
                                pg(a, "мог", "могла"),
                                your_acc(k),
                                nom(a),
                                nom(k)
                            ),
                            format!("Мне было бы выгодно отдать {} за {} на {s}.", acc(a), your_acc(k)),
                            format!("{} на {s} под ударом более дешёвой фигуры — размен был бы в мою пользу.", cap(&your(k))),
                            format!("{} на {s} {guarded}, но {} дешевле — я {could} бы {it} забрать.", cap(&your(k)), my(a)),
                            format!("Защита бы не помогла: {} за {} на {s} — выгодный для меня обмен.", acc(a), your_acc(k)),
                            format!("Я {could} бы отдать {} за {} на {s}, и это было бы выгодно.", acc(a), your_acc(k)),
                            format!("Даже под защитой {} на {s} было не спасти: {} дешевле.", your_acc(k), my(a)),
                            format!("Выгодная сделка была рядом: {} за {} на {s}.", my(a), your_acc(k)),
                            format!("{} дешевле, чем {} на {s}, — я чуть не {} {it}.", cap(&my(a)), your(k), me.of("забрал", "забрала")),
                            format!("{} за {} на {s} — такой обмен мне бы понравился.", cap(nom(a)), acc(k)),
                        ]
                    }
                    (None, true) => vec![
                        format!("{} на {s} забирает моя фигура подешевле.", cap(&your_acc(k))),
                        format!("{} на {s} {guarded}, но я беру {it} фигурой подешевле.", cap(&your(k))),
                        format!("Отдаю фигуру подешевле за {} на {s}.", your_acc(k)),
                        format!("Защита не спасает {} на {s}: моя фигура дешевле.", your_acc(k)),
                        format!("{} на {s} стоит больше, чем моя фигура, которая {it} берёт.", cap(&your(k))),
                    ],
                    (None, false) => vec![
                        format!("{} на {s} могла бы забрать моя фигура подешевле.", cap(&your_acc(k))),
                        format!("Моя фигура подешевле могла бы забрать {} на {s}.", your_acc(k)),
                        format!("Я {could} бы отдать фигуру подешевле за {} на {s}.", your_acc(k)),
                        format!("Защита не спасла бы {} на {s}: моя фигура дешевле.", your_acc(k)),
                        format!("{} на {s} стоит больше, чем моя фигура, которая на {} нападает.", cap(&your(k)), pg(k, "него", "неё")),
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
                    format!("За {} на {s} некому заступиться", your_acc(k)),
                ],
                Hang::Left => vec![
                    format!("{} на {s} всё ещё под ударом", cap(&your(k))),
                    format!("{} на {s} так и {left} под ударом", cap(&your(k))),
                    format!("{} на {s} нужно было спасать", cap(&your_acc(k))),
                    format!("{} на {s} {left} в опасности", cap(&your(k))),
                    format!("{} на {s} никто не спас", cap(&your_acc(k))),
                ],
                Hang::Exposed => vec![
                    format!("Теперь {} на {s} без защиты", your(k)),
                    format!("Этот ход оставил {} на {s} без защиты", your_acc(k)),
                    format!("После этого хода {} на {s} некому защитить", your_acc(k)),
                    format!("{} на {s} {} защиты", cap(&your(k)), pg(k, "лишился", "лишилась")),
                    format!("Теперь {} на {s} ничто не защищает", your_acc(k)),
                ],
            };
            let results: Vec<String> = if realized {
                vec![
                    ", и я этим пользуюсь.".into(),
                    " — забираю!".into(),
                    format!(", и я {it} беру."),
                    format!(", так что я {it} забираю."),
                    " — спасибо, забираю!".into(),
                    ", и я этого не упущу.".into(),
                ]
            } else {
                vec![
                    format!(" — я {could} бы {it} забрать."),
                    format!(", и я {could} бы {it} взять."),
                    format!(" — повезло, что я {it} не {}!", me.of("забрал", "забрала")),
                    format!(" — я чуть не {} {it}.", me.of("забрал", "забрала")),
                    format!(", но я этого не {}.", me.of("заметил", "заметила")),
                    format!(" — я {could} бы {it} взять, но {} момент.", me.of("упустил", "упустила")),
                ]
            };
            combine(&causes, &results.iter().map(String::as_str).collect::<Vec<_>>())
        }
        Reason::Fork { by, targets: [a, b] } => {
            let (a, b) = (your_acc(*a), your_acc(*b));
            match (by, realized) {
                (Some((k, _)), true) => {
                    let k = *k;
                    vec![
                        format!("Этот ход позволяет {} напасть сразу на {a} и {b} — смотри!", ru_dat_my(k)),
                        format!("Сейчас будет вилка: {} нападёт и на {a}, и на {b}.", my(k)),
                        format!("Теперь я могу атаковать сразу {a} и {b} — так и сделаю."),
                        format!("Вилка! {} нападёт сразу на {a} и {b}.", cap(&my(k))),
                        format!("Сейчас {} атакует сразу две цели: {a} и {b}.", my(k)),
                        format!("Осторожно: {} может одним ходом напасть на {a} и {b} — и нападёт.", my(k)),
                        format!("Один ход — и {} нападает и на {a}, и на {b}.", my(k)),
                        format!("Две твои фигуры под прицелом: {} нападёт на {a} и {b} одновременно.", my(k)),
                    ]
                }
                (Some((k, reply)), false) => {
                    let (k, reply) = (*k, Lang::Ru.san(reply));
                    let k_could = pg(k, "мог", "могла");
                    vec![
                        format!("{} {k_could} бы напасть сразу на {a} и {b} ходом {reply}.", cap(&my(k))),
                        format!("Я {could} бы сыграть {reply} и напасть сразу на {a} и {b}."),
                        format!("У меня был ход {reply} — вилка на {a} и {b}."),
                        format!("Ходом {reply} {} {k_could} бы атаковать сразу {a} и {b}.", my(k)),
                        format!("Ход {reply} был вилкой на {a} и {b} — я его {}.", me.of("упустил", "упустила")),
                        format!("{} {k_could} бы устроить вилку на {a} и {b}: {reply}.", cap(&my(k))),
                        format!("Тебе повезло: ход {reply} нападал сразу на {a} и {b}."),
                        format!("У меня было двойное нападение: {reply} — на {a} и {b}."),
                    ]
                }
                (None, true) => vec![
                    format!("Теперь у меня есть ход, который нападает сразу на {a} и {b} — смотри!"),
                    format!("Вилка! Я нападаю сразу на {a} и {b}."),
                    format!("У меня сразу две цели — нападаю на {a} и {b}."),
                    format!("Теперь один мой ход нападает и на {a}, и на {b}."),
                    format!("Осторожно: будет двойное нападение на {a} и {b}."),
                ],
                (None, false) => vec![
                    format!("У меня был ход, который нападал сразу на {a} и {b}."),
                    format!("Я {could} бы напасть сразу на {a} и {b}."),
                    format!("Тебе повезло: я {could} бы атаковать сразу {a} и {b}."),
                    format!("У меня было двойное нападение на {a} и {b}."),
                    format!("Один мой ход мог бы атаковать и {a}, и {b}."),
                ],
            }
        }
        Reason::MissedCapture { kind, sq } => {
            let s = square_name(*sq);
            match kind {
                Some(k) => {
                    let k = *k;
                    vec![
                        format!("Можно было забрать {} на {s}.", my_acc(k)),
                        format!("{} на {s} так и {} в плен.", cap(&my(k)), pg(k, "просился", "просилась")),
                        format!("{} на {s} можно было взять.", cap(&my_acc(k))),
                        format!("На {s} {} {} — {} можно было забрать.", pg(k, "стоял", "стояла"), my(k), it(k)),
                        format!("Была возможность забрать {} на {s}.", my_acc(k)),
                        format!("{} на {s} {}, когда {} заберут.", cap(&my(k)), pg(k, "ждал", "ждала"), it(k)),
                        format!("Смотри: {} на {s} {} стать твоей добычей.", my(k), pg(k, "мог", "могла")),
                        format!("Нужно было забрать {} на {s}.", my_acc(k)),
                        format!("{} на {s} можно было легко поймать.", cap(&my_acc(k))),
                        format!("Был шанс выиграть {} на {s}.", my_acc(k)),
                    ]
                }
                None => vec![
                    format!("Можно было забрать мою фигуру на {s}."),
                    format!("Мою фигуру на {s} можно было взять."),
                    format!("Была возможность забрать мою фигуру на {s}."),
                    format!("Мою фигуру на {s} стоило забрать."),
                    format!("Смотри: моя фигура на {s} могла стать твоей добычей."),
                    format!("Нужно было забрать мою фигуру на {s}."),
                ],
            }
        }
        Reason::Threat { reply } => match (reply, realized) {
            (_, true) => strings(&[
                "Это дало мне сильный ответ — смотри!",
                "Теперь у меня есть сильный ход, и я его сделаю.",
                "Этот ход позволяет мне хорошо ответить.",
                "Теперь мой ответ будет для тебя неприятным.",
                "Теперь моя очередь атаковать — смотри.",
                "Это даёт мне хорошую возможность.",
                "У меня есть хороший ответ.",
                "Теперь я могу нанести ответный удар.",
            ]),
            (Some(r), false) => {
                let r = Lang::Ru.san(r);
                vec![
                    format!("У меня был сильный ответ: {r}."),
                    format!("Я {could} бы ответить {r}, и тебе стало бы трудно."),
                    format!("Ход {r} был бы для тебя неприятен — повезло, что я его не {}.", me.of("сыграл", "сыграла")),
                    format!("После этого хода у меня появился сильный ход {r}."),
                    format!("Ход {r} был для меня сильным ответом, но я его не {}.", me.of("сыграл", "сыграла")),
                    format!("У меня был ход {r}, и тебе пришлось бы трудно."),
                    format!("После этого хода ход {r} был для меня очень хорош."),
                    format!("Тебе повезло, что я не {} ход {r}.", me.of("нашёл", "нашла")),
                ]
            }
            (None, false) => vec![
                "У меня был сильный ответ.".into(),
                format!("Я {could} бы ответить очень неприятно."),
                "У меня был очень хороший ответ.".into(),
                format!("Этот ход дал мне шанс, но я его {}.", me.of("упустил", "упустила")),
                format!("Я {could} бы нанести ответный удар, но не {}.", me.of("стал", "стала")),
            ],
        },
    }
}

/// Dative: "моему коню" / "моей ладье".
fn ru_dat_my(kind: Kind) -> String {
    format!("{} {}", pg(kind, "моему", "моей"), ru_dat(kind))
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
        assert_eq!(could.len(), 30);

        let cheaper = Reason::Hangs { kind: Kind::Queen, sq: 28, attacker: Some(Kind::Knight), how: Hang::Moved, defended: true };
        assert!(Lang::Ru.reason(&cheaper, false, Gender::Male)[0].starts_with("Мой конь мог бы забрать твоего ферзя на e4"));
        let fork = Reason::Fork { by: Some((Kind::Knight, "Nc7+".into())), targets: [Kind::King, Kind::Rook] };
        assert!(Lang::Ru.reason(&fork, false, Gender::Female).contains(&"Я могла бы сыграть Кc7+ и напасть сразу на твоего короля и твою ладью.".to_owned()));
    }

    /// Every message of the coach, for every piece and voice: (how many
    /// phrasings it must have at least, the phrasings).
    fn all_messages(lang: Lang, me: Gender) -> Vec<(usize, Vec<String>)> {
        let kinds = [Kind::Pawn, Kind::Knight, Kind::Bishop, Kind::Rook, Kind::Queen];
        let mut out = vec![
            (10, lang.excellent(me)),
            (10, lang.good()),
            (10, lang.castled()),
            (10, lang.promoted()),
            (10, lang.ok_lead()),
            (8, lang.inaccuracy_lead()),
            (8, lang.slightly_better("Nf3", me)),
            (10, lang.missed_mate("Qh7#")),
            (10, lang.mistake()),
            (10, lang.blunder()),
            (8, lang.better_was("Nf3")),
            (8, lang.try_undo()),
            (10, lang.i_castle("O-O")),
            (10, lang.i_check("Bb5+")),
            (10, lang.i_play("e5")),
            (8, lang.in_check()),
            (10, lang.mate_in(1)),
            (10, lang.mate_in(3)),
            (10, lang.can_win_something(me)),
            (10, lang.strong_move_exists()),
            (10, lang.tip_castle()),
            (10, lang.tip_develop()),
            (10, lang.tip_center()),
            (10, lang.new_game(Color::Black, 3)),
            (10, lang.move_taken_back()),
            (10, lang.hint_move("Nf3")),
            (10, lang.you_won()),
            (10, lang.i_won()),
            (10, lang.draw(Outcome::Stalemate)),
            (10, lang.idea(&Idea::Check)),
            (10, lang.idea(&Idea::Castle)),
            (10, lang.idea(&Idea::Center)),
            (10, lang.idea(&Idea::Promotes)),
        ];
        for c in [Concern::EarlyQueen, Concern::KingWalk, Concern::RookPawn] {
            out.push((10, lang.concern(c)));
        }
        for &k in &kinds {
            out.push((10, lang.took_back(k)));
            out.push((10, lang.exchange(k, Kind::Bishop)));
            out.push((10, lang.good_trade(Kind::Pawn, k)));
            out.push((10, lang.won_piece(k)));
            out.push((10, lang.i_take(k, "e4", "Nxe4")));
            out.push((8, lang.under_attack(k, "e4")));
            out.push((10, lang.hint_piece(k, "e4")));
            out.push((10, lang.idea(&Idea::Saves { kind: k, sq: 28 })));
            out.push((10, lang.idea(&Idea::Attacks { kind: k, sq: 28 })));
            out.push((10, lang.idea(&Idea::Develops(k))));
            for realized in [true, false] {
                let r = |reason: Reason| lang.reason(&reason, realized, me);
                for how in [Hang::Moved, Hang::Left, Hang::Exposed] {
                    out.push((25, r(Reason::Hangs { kind: k, sq: 28, attacker: Some(Kind::Pawn), how, defended: false })));
                    out.push((25, r(Reason::Hangs { kind: k, sq: 28, attacker: None, how, defended: false })));
                }
                out.push((10, r(Reason::Hangs { kind: k, sq: 28, attacker: Some(Kind::Pawn), how: Hang::Moved, defended: true })));
                out.push((5, r(Reason::Hangs { kind: k, sq: 28, attacker: None, how: Hang::Moved, defended: true })));
                out.push((10, r(Reason::MissedCapture { kind: Some(k), sq: 28 })));
                out.push((8, r(Reason::Fork { by: Some((k, "Nc7+".into())), targets: [Kind::King, Kind::Rook] })));
            }
        }
        for realized in [true, false] {
            let r = |reason: Reason| lang.reason(&reason, realized, me);
            out.push((10, r(Reason::AllowsMate(1))));
            out.push((10, r(Reason::AllowsMate(2))));
            out.push((5, r(Reason::Fork { by: None, targets: [Kind::Queen, Kind::Rook] })));
            out.push((6, r(Reason::MissedCapture { kind: None, sq: 28 })));
            out.push((8, r(Reason::Threat { reply: Some("Qh4".into()) })));
            out.push((5, r(Reason::Threat { reply: None })));
        }
        out
    }

    #[test]
    fn every_message_has_many_clean_variants() {
        for lang in [Lang::En, Lang::Ru] {
            for me in [Gender::Female, Gender::Male] {
                for (min, list) in all_messages(lang, me) {
                    assert!(list.len() >= min, "{lang:?} needs {min} variants: {list:?}");
                    let mut unique = list.clone();
                    unique.sort();
                    unique.dedup();
                    assert_eq!(unique.len(), list.len(), "{lang:?}: duplicates in {list:?}");
                    for text in &list {
                        assert!(!text.contains("  ") && !text.contains(" ,") && !text.contains(" ."), "{lang:?}: spacing in {text:?}");
                        assert!(text.trim() == text && !text.is_empty(), "{lang:?}: {text:?}");
                        // The player's gender is unknown: no past tense about "ты".
                        if lang == Lang::Ru {
                            assert!(!text.contains("ты победил") && !text.contains("ты ошибся"), "{text:?}");
                        }
                    }
                }
            }
        }
    }
}
