mod density;
mod fixtures;
mod layout;
mod rules;
mod wrapping;

/// Drop every SGR escape: the coloured frame and the plain frame must be the
/// same text once style is removed.
pub(crate) fn strip_sgr(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            for e in chars.by_ref() {
                if e.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}
