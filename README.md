# Blind Chess

A chess game for learning, made with children in mind. You play against a
computer opponent while a friendly coach comments on every move: it praises
good moves, explains mistakes in plain words, warns about pieces under
attack, and can read everything aloud for players who can't read yet.

The game speaks **Russian** by default; switch to English with the
**RU/EN** button.

The name comes from its **blind mode**: the computer's pieces hide in the
shadows, and you have to remember where they are.

## Features

- **Ten levels**, from beginner to expert.
- **Built-in coach.** After a weak move it says *why* it was weak: the move
  allows checkmate, leaves a piece unprotected or attacked by a cheaper one,
  allows a fork, or misses a capture. Then it names the better move.
- **Hints.** The first press points at the piece to move; the second shows the move.
- **Undo** takes back your last move (and the computer's reply).
- **Voice.** The coach's comments are read aloud, with chess notation turned
  into words ("Кxd5+" is read as "конь бьёт дэ 5, шах"). **Repeat** reads
  the last turn's messages again.
- **Blind mode** (fog of war):
  - The computer's pieces are grey silhouettes. You see that something
    stands on a square, but not what.
  - The piece the computer just moved is shown, and both of its squares
    are highlighted, until you reply.
  - Its earlier moves show as `?` in the move list, and the coach doesn't
    name pieces you can't see.
  - Everything is revealed when the game ends.
- **Flashlight** (an option of blind mode): every square your pieces attack
  or can move to lights up, and the computer's pieces on those squares are
  revealed. A rook, bishop or queen sees up to the first piece in its path,
  but not what stands behind it.
- **Resizable window.** Maximize it and the board scales to fit.

## Running

You need [Rust](https://rustup.rs/) 1.88 or newer.

```sh
cargo run --release
```

The game is built on [macroquad](https://macroquad.rs/), so it runs on Linux,
macOS and Windows. It is developed and tested on Linux. On Linux no development packages are needed: the window library loads
OpenGL and X11 at runtime.

### Android TV

The game also builds as an APK for Android TV (and Android phones). On a TV
it is played with the remote: the arrows move a blue frame over the board
and the buttons, **OK** selects, and **Back** cancels a selection or leaves
the game. The coach speaks through Android's text-to-speech.

```sh
rustup target add aarch64-linux-android armv7-linux-androideabi
sdkmanager "ndk;27.2.12479018" "platforms;android-34" "build-tools;34.0.0"
android/build.sh
adb install -r android/build/blind_chess.apk
```

`build.sh` expects the Android SDK in `$ANDROID_HOME` (default
`~/Android/Sdk`) and a JDK. The APK is signed with a debug key
(`android/debug.keystore`, created on the first build), which is fine for
installing with adb but not for an app store. An APK signed with a different
key can't replace an installed one: uninstall the old one first
(`adb uninstall rust.blindchess`).

The arrow keys, Enter and Escape work the same way on desktops.

### Voice

Speech uses a text-to-speech program installed on your computer. The game
picks the best one it finds when it starts:

| System | Program | Install |
|---|---|---|
| Linux (Russian, recommended) | RHVoice | `sudo apt install rhvoice rhvoice-russian` |
| Linux (any language) | speech-dispatcher or espeak-ng | `sudo apt install espeak-ng` |
| macOS | `say` (built in) | — |

If none is found, the game shows the install command in the coach panel and
the voice stays off. Windows has no voice support yet.

## How to play

Click a piece and then a square, or drag the piece. The panel on the right has:

| Button | What it does |
|---|---|
| Играть белыми / чёрными | New game as White or Black |
| Ход назад | Undo |
| Подсказка | Hint (press twice to see the move) |
| Режим | Normal → blind → blind with flashlight |
| Перевернуть | Flip the board |
| Тренер | Coach comments on or off |
| Голос / Повторить | Female voice → male voice → off / read the last messages again |
| − / + | Computer level, 1 to 10 |
| RU / EN | Language |

## Project layout

| File | Contents |
|---|---|
| `src/main.rs` | Window, drawing, input and game flow |
| `src/board.rs` | Board representation, move generation, notation (SAN, FEN) |
| `src/engine.rs` | Alpha-beta search and the level settings |
| `src/coach.rs` | Judging moves, explaining mistakes, advice |
| `src/fog.rs` | What the player can see in blind and flashlight modes |
| `src/i18n.rs` | All texts, in Russian and English |
| `src/speech.rs` | Reading comments aloud |
| `src/render.rs` | Vector-drawn pieces |
| `src/game.rs` | Game history and results |
| `android/` | Android wrapper: Java activity, manifest, icons, `build.sh` |

Run the tests with `cargo test`. Two slower, ignored tests are useful when
tuning: `cargo test --release ladder -- --ignored --nocapture` plays the
levels against each other, and `commentary_demo` prints the coach's
comments for a simulated game.

## License

[MIT](LICENSE). The text font, [DejaVu Sans](https://dejavu-fonts.github.io/),
is included in `assets/` under its own free license
(`assets/DejaVuSans-LICENSE.txt`).
