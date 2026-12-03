// ANSI styles, or empty strings when colour is off, so a piped run never leaks an
// SGR escape. `cmduse`'s palette, shared with the four siblings.
use super::DEFAULT_BAR_WIDTH;

pub struct Ink {
    pub colour: bool,
    pub bar_width: usize,
    pub bold: &'static str,
    pub dim: &'static str,
    pub reset: &'static str,
    pub cyan: &'static str,
    pub green: &'static str,
    pub yellow: &'static str,
    pub red: &'static str,
}

impl Ink {
    pub fn new(colour: bool) -> Self {
        if colour {
            Self {
                colour,
                bar_width: DEFAULT_BAR_WIDTH,
                bold: crate::render::BOLD,
                dim: crate::render::DIM,
                reset: crate::render::RESET,
                cyan: crate::render::CYAN,
                green: crate::render::GREEN,
                yellow: crate::render::YELLOW,
                red: crate::render::RED,
            }
        } else {
            Self {
                colour,
                bar_width: DEFAULT_BAR_WIDTH,
                bold: "",
                dim: "",
                reset: "",
                cyan: "",
                green: "",
                yellow: "",
                red: "",
            }
        }
    }

    /// Override the gauge width (`--bar-width`); chains after `new`.
    pub fn width(mut self, width: usize) -> Self {
        self.bar_width = width;
        self
    }

    /// Colour a finished string, so padding decided before colouring survives.
    pub fn cyan_on(&self, text: String) -> String {
        format!("{}{text}{}", self.cyan, self.reset)
    }

    pub fn dim_on(&self, text: String) -> String {
        format!("{}{text}{}", self.dim, self.reset)
    }

    pub fn bold_on(&self, text: String) -> String {
        format!("{}{text}{}", self.bold, self.reset)
    }

    /// Severity for a used share — `cmduse`'s thresholds, so the four binaries
    /// colour the same number the same way.
    pub fn for_pct(&self, used: f64) -> &'static str {
        if !self.colour {
            ""
        } else if used >= 90.0 {
            self.red
        } else if used >= 70.0 {
            self.yellow
        } else {
            self.green
        }
    }
}
