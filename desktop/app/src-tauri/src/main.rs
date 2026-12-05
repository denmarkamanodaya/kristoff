//! `LexPH` desktop entry point.

use std::io::Write;

fn main() {
    if let Err(e) = lexph_app::run() {
        let _ = writeln!(std::io::stderr(), "LexPH could not start: {e}");
        std::process::exit(1);
    }
}
