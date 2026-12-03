//! Development twin of `quse`: same code, different binary name, so a local
//! build never shadows the installed `quse`. Consumers can target it with
//! `QUSE_BIN=qusedev`.
fn main() {
    cmd_usage::signals::install();
    cmd_usage::quse::run();
}
