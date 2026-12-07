//! The game as an Android library. The Java activity loads it with
//! `System.loadLibrary("blind_chess")`; miniquad's JNI callbacks then call
//! `quad_main`, which runs the game's ordinary `main`.

#[path = "../src/main.rs"]
mod app;

// The game's modules refer to each other as `crate::board` and so on, as in
// the desktop build, where main.rs is the crate root.
pub(crate) use app::{board, coach, engine, fog, game, i18n, phrases};

#[unsafe(no_mangle)]
pub extern "C" fn quad_main() {
    app::main();
}
