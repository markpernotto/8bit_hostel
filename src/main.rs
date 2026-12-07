// Native binary entry. All game logic lives in `src/lib.rs` so the same code
// compiles to both the native binary and the wasm32 cdylib for browser play.
fn main() -> bracket_lib::prelude::BError {
    hostel::run()
}
