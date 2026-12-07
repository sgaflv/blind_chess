//! Reads the coach's comments aloud, for players who cannot read yet.
//!
//! On Android this uses the system text-to-speech (see `android/`).
//! On desktops it uses whatever speech program is installed, in order of quality:
//! RHVoice (`RHVoice-test`, natural Russian voices), speech-dispatcher
//! (`spd-say`), espeak-ng / espeak, or `say` on macOS. On Ubuntu:
//!   sudo apt install rhvoice rhvoice-russian
//!
//! Lines are spoken one after another on a background thread; `stop` cuts
//! the current line short and drops the queue.

use crate::i18n::Lang;

#[cfg(not(target_os = "android"))]
pub use desktop::Speaker;

#[cfg(target_os = "android")]
pub use android::Speaker;

#[cfg(not(target_os = "android"))]
mod desktop {
    use super::spoken;
    use crate::i18n::{Gender, Lang};
    use std::collections::VecDeque;
    use std::io::Write;
    use std::path::Path;
    use std::process::{Child, Command, Stdio};
    use std::sync::mpsc::{self, RecvTimeoutError, Sender};
    use std::time::Duration;

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    enum Engine {
        RhVoice,
        SpdSay,
        EspeakNg,
        Espeak,
        MacSay,
    }

    impl Engine {
        fn program(self) -> &'static str {
            match self {
                Engine::RhVoice => "RHVoice-test",
                Engine::SpdSay => "spd-say",
                Engine::EspeakNg => "espeak-ng",
                Engine::Espeak => "espeak",
                Engine::MacSay => "say",
            }
        }

        /// Engines worth trying for a language, best first.
        fn candidates(lang: Lang) -> &'static [Engine] {
            match lang {
                Lang::Ru => &[Engine::RhVoice, Engine::MacSay, Engine::SpdSay, Engine::EspeakNg, Engine::Espeak],
                Lang::En => &[Engine::MacSay, Engine::SpdSay, Engine::EspeakNg, Engine::Espeak],
            }
        }

        fn command(self, line: &Line) -> Command {
            let (ru, female) = (line.lang == Lang::Ru, line.gender == Gender::Female);
            let code = if ru { "ru" } else { "en" };
            let text = line.text.as_str();
            let mut cmd = Command::new(self.program());
            match self {
                // Reads the text from stdin (see `spawn`).
                Engine::RhVoice => cmd.args(["-p", &rhvoice_profile(line.gender)]),
                Engine::SpdSay => cmd.args(["-w", "-l", code, "-t", if female { "female1" } else { "male1" }, text]),
                Engine::EspeakNg | Engine::Espeak => {
                    let voice = if female { format!("{code}+f3") } else { code.to_owned() };
                    cmd.args(["-v", &voice, "-s", "150", text])
                }
                Engine::MacSay => {
                    let voice = match (ru, female) {
                        (true, true) => "Milena",
                        (true, false) => "Yuri",
                        (false, true) => "Samantha",
                        (false, false) => "Alex",
                    };
                    cmd.args(["-v", voice, text])
                }
            };
            cmd
        }

        fn spawn(self, line: &Line) -> Option<Child> {
            let text = &line.text;
            let mut child = self
                .command(line)
                .stdin(if self == Engine::RhVoice { Stdio::piped() } else { Stdio::null() })
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .ok()?;
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            Some(child)
        }

        /// Silences speech that outlives the killed process (speech-dispatcher
        /// keeps talking after `spd-say` exits).
        fn cancel(self) {
            if self == Engine::SpdSay {
                let _ = Command::new("spd-say").arg("-C").stdout(Stdio::null()).stderr(Stdio::null()).status();
            }
        }
    }

    fn installed(program: &str) -> bool {
        std::env::var_os("PATH").is_some_and(|paths| std::env::split_paths(&paths).any(|dir| Path::new(&dir).join(program).is_file()))
    }

    fn find_engine(lang: Lang) -> Option<Engine> {
        Engine::candidates(lang).iter().copied().find(|e| installed(e.program()))
    }

    /// The RHVoice Russian voice to use: the first installed voice of the
    /// wanted gender, else any installed Russian voice.
    fn rhvoice_profile(gender: Gender) -> String {
        const FEMALE: [&str; 5] = ["anna", "elena", "irina", "tatiana", "victoria"];
        const MALE: [&str; 6] = ["aleksandr", "mikhail", "pavel", "yuriy", "artemiy", "vitaliy"];
        let installed: Vec<String> = ["/usr/share/RHVoice/voices", "/usr/local/share/RHVoice/voices"]
            .iter()
            .filter_map(|dir| std::fs::read_dir(dir).ok())
            .flatten()
            .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
            .map(|name| name.to_lowercase())
            .collect();
        let (wanted, other): (&[&str], &[&str]) = match gender {
            Gender::Female => (&FEMALE, &MALE),
            Gender::Male => (&MALE, &FEMALE),
        };
        wanted
            .iter()
            .chain(other)
            .find(|v| installed.iter().any(|i| i == *v))
            .unwrap_or(&wanted[0])
            .to_string()
    }

    /// One line to speak.
    struct Line {
        engine: Engine,
        lang: Lang,
        gender: Gender,
        text: String,
    }

    enum Cmd {
        Say(Line),
        Stop,
        /// Stop, then confirm on the channel (used when the game closes).
        Quit(Sender<()>),
    }

    /// Drops queued lines and cuts the current one short.
    fn silence(queue: &mut VecDeque<Line>, current: &mut Option<(Engine, Child)>) {
        queue.clear();
        if let Some((engine, mut child)) = current.take() {
            let _ = child.kill();
            let _ = child.wait();
            engine.cancel();
        }
    }

    pub struct Speaker {
        tx: Sender<Cmd>,
        ru: Option<Engine>,
        en: Option<Engine>,
    }

    impl Speaker {
        pub fn new() -> Self {
            let (tx, rx) = mpsc::channel::<Cmd>();
            std::thread::spawn(move || {
                let mut queue: VecDeque<Line> = VecDeque::new();
                let mut current: Option<(Engine, Child)> = None;
                loop {
                    let cmd = if current.is_none() && queue.is_empty() {
                        match rx.recv() {
                            Ok(c) => Some(c),
                            Err(_) => return,
                        }
                    } else {
                        match rx.recv_timeout(Duration::from_millis(50)) {
                            Ok(c) => Some(c),
                            Err(RecvTimeoutError::Timeout) => None,
                            Err(RecvTimeoutError::Disconnected) => return,
                        }
                    };
                    match cmd {
                        Some(Cmd::Say(line)) => queue.push_back(line),
                        Some(Cmd::Stop) => silence(&mut queue, &mut current),
                        Some(Cmd::Quit(done)) => {
                            silence(&mut queue, &mut current);
                            let _ = done.send(());
                            return;
                        }
                        None => {}
                    }
                    if let Some((_, child)) = &mut current
                        && !matches!(child.try_wait(), Ok(None))
                    {
                        current = None;
                    }
                    while current.is_none()
                        && let Some(line) = queue.pop_front()
                    {
                        current = line.engine.spawn(&line).map(|c| (line.engine, c));
                    }
                }
            });
            Speaker { tx, ru: find_engine(Lang::Ru), en: find_engine(Lang::En) }
        }

        pub fn available(&self, lang: Lang) -> bool {
            self.engine(lang).is_some()
        }

        fn engine(&self, lang: Lang) -> Option<Engine> {
            match lang {
                Lang::Ru => self.ru,
                Lang::En => self.en,
            }
        }

        /// Queues `text` to be read after anything already queued.
        pub fn say(&self, lang: Lang, gender: Gender, text: &str) {
            if let Some(engine) = self.engine(lang) {
                let _ = self.tx.send(Cmd::Say(Line { engine, lang, gender, text: spoken(lang, text) }));
            }
        }

        pub fn stop(&self) {
            let _ = self.tx.send(Cmd::Stop);
        }

        /// Silences speech for good and waits (briefly) until it has stopped,
        /// so no voice outlives the game.
        pub fn shutdown(&self) {
            let (done, wait) = mpsc::channel();
            if self.tx.send(Cmd::Quit(done)).is_ok() {
                let _ = wait.recv_timeout(Duration::from_millis(500));
            }
        }
    }
}

/// Android: the activity's text-to-speech (`speak` and `stopSpeech` in
/// `android/java/MainActivity.java`), called through JNI.
#[cfg(target_os = "android")]
mod android {
    use super::spoken;
    use crate::i18n::{Gender, Lang};
    use macroquad::miniquad::native::android::{ACTIVITY, attach_jni_env, ndk_sys};
    use std::ffi::CString;

    pub struct Speaker;

    impl Speaker {
        pub fn new() -> Self {
            Speaker
        }

        /// Android TV and phones always have a speech engine.
        pub fn available(&self, _lang: Lang) -> bool {
            true
        }

        pub fn say(&self, lang: Lang, gender: Gender, text: &str) {
            let code = match lang {
                Lang::Ru => "ru",
                Lang::En => "en",
            };
            call_speak(&spoken(lang, text), code, gender == Gender::Female);
        }

        pub fn stop(&self) {
            unsafe {
                let env = attach_jni_env();
                macroquad::miniquad::call_void_method!(env, ACTIVITY, "stopSpeech", "()V");
            }
        }

        pub fn shutdown(&self) {
            self.stop();
        }
    }

    fn call_speak(text: &str, lang: &str, female: bool) {
        // The texts never contain NUL; skip the line if one ever does.
        let (Ok(text), Ok(lang)) = (CString::new(text), CString::new(lang)) else { return };
        unsafe {
            let env = attach_jni_env();
            let new_string = (**env).NewStringUTF.unwrap();
            let delete = (**env).DeleteLocalRef.unwrap();
            let (jtext, jlang) = (new_string(env, text.as_ptr()), new_string(env, lang.as_ptr()));
            macroquad::miniquad::call_void_method!(
                env,
                ACTIVITY,
                "speak",
                "(Ljava/lang/String;Ljava/lang/String;Z)V",
                jtext,
                jlang,
                female as ndk_sys::jint
            );
            delete(env, jtext);
            delete(env, jlang);
        }
    }
}

// ---- making text speakable -------------------------------------------------

/// Rewrites chess notation in `text` as words: in Russian "Кxd5+" becomes
/// "конь бьёт дэ 5, шах", in English "knight takes d5, check".
pub fn spoken(lang: Lang, text: &str) -> String {
    text.split(' ')
        .map(|word| {
            let start = word.find(|c: char| c != '(' && c != '«').unwrap_or(word.len());
            let end = word.trim_end_matches(|c: char| ".,!?:;)»".contains(c)).len().max(start);
            match speak_move(lang, &word[start..end]) {
                Some(words) => format!("{}{words}{}", &word[..start], &word[end..]),
                None => word.to_owned(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Pieces as written in notation: (letter, name, name after "into").
fn pieces(lang: Lang) -> &'static [(&'static str, &'static str, &'static str)] {
    match lang {
        Lang::Ru => &[("Кр", "король", "короля"), ("Ф", "ферзь", "ферзя"), ("Л", "ладья", "ладью"), ("С", "слон", "слона"), ("К", "конь", "коня")],
        Lang::En => &[("K", "king", "king"), ("Q", "queen", "queen"), ("R", "rook", "rook"), ("B", "bishop", "bishop"), ("N", "knight", "knight")],
    }
}

fn file_name(lang: Lang, file: char) -> String {
    match lang {
        Lang::En => file.to_string(),
        // How Russian players say the files: "е два - е четыре".
        Lang::Ru => match file {
            'a' => "а",
            'b' => "бэ",
            'c' => "цэ",
            'd' => "дэ",
            'e' => "е",
            'f' => "эф",
            'g' => "же",
            _ => "аш",
        }
        .to_owned(),
    }
}

/// Words for a move or square in notation, or None if `s` is not one.
fn speak_move(lang: Lang, s: &str) -> Option<String> {
    let ru = lang == Lang::Ru;
    let mut out: Vec<String> = Vec::new();
    let mut rest = s;
    if let Some(r) = rest.strip_prefix("O-O-O") {
        out.push((if ru { "длинная рокировка" } else { "castles long" }).to_owned());
        rest = r;
    } else if let Some(r) = rest.strip_prefix("O-O") {
        out.push((if ru { "короткая рокировка" } else { "castles short" }).to_owned());
        rest = r;
    } else {
        let has_square = s.as_bytes().windows(2).any(|w| (b'a'..=b'h').contains(&w[0]) && (b'1'..=b'8').contains(&w[1]));
        if !has_square {
            return None;
        }
        if let Some(&(letter, name, _)) = pieces(lang).iter().find(|(l, _, _)| rest.starts_with(l)) {
            out.push(name.to_owned());
            rest = &rest[letter.len()..];
        }
    }
    let mut chars = rest.char_indices().peekable();
    let mut square = String::new();
    while let Some((i, c)) = chars.next() {
        match c {
            'a'..='h' => {
                if !square.is_empty() {
                    out.push(std::mem::take(&mut square));
                }
                square = file_name(lang, c);
            }
            '1'..='8' => {
                square.push(' ');
                square.push(c);
                out.push(std::mem::take(&mut square));
            }
            'x' => {
                if !square.is_empty() {
                    out.push(std::mem::take(&mut square));
                }
                out.push((if ru { "бьёт" } else { "takes" }).to_owned());
            }
            '=' => {
                let after = &rest[i + 1..];
                let &(letter, _, into) = pieces(lang).iter().find(|(l, _, _)| after.starts_with(l))?;
                out.push(format!("{} {into}", if ru { "превращается в" } else { "promotes to" }));
                for _ in 0..letter.chars().count() {
                    chars.next();
                }
            }
            '+' => out.push((if ru { ", шах" } else { ", check" }).to_owned()),
            '#' => out.push((if ru { ", мат" } else { ", checkmate" }).to_owned()),
            _ => return None,
        }
    }
    if !square.is_empty() {
        out.push(square);
    }
    Some(out.join(" ").replace(" ,", ","))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speaks_russian_moves() {
        assert_eq!(spoken(Lang::Ru, "Мой ход: Кxd5+."), "Мой ход: конь бьёт дэ 5, шах.");
        assert_eq!(spoken(Lang::Ru, "Я беру твоего коня на c3 (Сxc3)."), "Я беру твоего коня на цэ 3 (слон бьёт цэ 3).");
        assert_eq!(spoken(Lang::Ru, "Подсказка: попробуй e4."), "Подсказка: попробуй е 4.");
        assert_eq!(spoken(Lang::Ru, "Ход Крg1 был лучше."), "Ход король же 1 был лучше.");
        assert_eq!(spoken(Lang::Ru, "Мой ход: exd8=Ф#."), "Мой ход: е бьёт дэ 8 превращается в ферзя, мат.");
        assert_eq!(spoken(Lang::Ru, "Я делаю рокировку (O-O)."), "Я делаю рокировку (короткая рокировка).");
        assert_eq!(spoken(Lang::Ru, "Ой-ой, этот ход теряет материал."), "Ой-ой, этот ход теряет материал.");
    }

    #[test]
    fn speaks_english_moves() {
        assert_eq!(spoken(Lang::En, "I play Nf3."), "I play knight f 3.");
        assert_eq!(spoken(Lang::En, "Hint: try Qxe5+."), "Hint: try queen takes e 5, check.");
    }
}
