// quse — Qwen Cloud Token Plan usage, same CLI shape as cmduse.
//
// The CLI body lives in the library (`cmd_usage::quse::run`), so this bin and
// its `qusedev` twin are both thin: same code, different binary name.
fn main() {
    cmd_usage::signals::install();
    cmd_usage::quse::run();
}
