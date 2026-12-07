//! The neutral frame model: what a binary supplies, never how it draws.

/// The unit a window's figures are measured in. One unit per row, so the cap
/// and the used half can never print in different formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Unit {
    /// Plan credits (OpenCode Go, OpenDesign, Qwen Cloud).
    #[default]
    Credits,
    /// US dollars (Command Code, OpenCode Go limits, OpenDesign spend).
    Dollars,
    /// Volcengine ARK Agent Fuel Points.
    Afp,
    Tokens,
    Requests,
}

impl Unit {
    /// The word printed after a non-money figure (`45,000 credits`). Dollars
    /// carry their own symbol, so their suffix is empty.
    pub fn label(self) -> &'static str {
        match self {
            Unit::Credits => "credits",
            Unit::Dollars => "",
            Unit::Afp => "AFP",
            Unit::Tokens => "tokens",
            Unit::Requests => "requests",
        }
    }

    /// The value in this unit, without the unit word.
    pub fn format(self, v: f64) -> String {
        match self {
            Unit::Dollars => cmduse_core::money(v),
            _ => crate::report_render::grouped(v),
        }
    }

    /// The value with its unit word where the unit has one (`45,000 credits`);
    /// money already carries its symbol (`$70.00`).
    pub fn format_with_unit(self, v: f64) -> String {
        match self.label() {
            "" => self.format(v),
            label => format!("{} {label}", self.format(v)),
        }
    }
}

/// Where a window's percentage came from. It decides the one formatting rule:
/// a server percent prints verbatim, a local (or blended) one is one decimal,
/// multiply-rounded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PctSource {
    Server,
    #[default]
    Local,
    /// A local figure that mixes a server reading with local spend; formatted
    /// like a local one, and labelled so it never reads as the server's own.
    Blended,
}

impl PctSource {
    /// The word the headline prints beside the figure.
    pub fn word(self) -> &'static str {
        match self {
            PctSource::Server => "server",
            PctSource::Local => "local",
            PctSource::Blended => "blended",
        }
    }
}

/// One meter row: a window, its reading, and everything needed to print it.
/// A row with `pct: None` has no reading at all and prints its `note` (or
/// `—`), never `0%`; `used` is then not a measurement and is not shown.
#[derive(Debug, Clone, Default)]
pub struct WindowRow {
    /// "Monthly", "5h", "wk", "Daily".
    pub label: String,
    pub used: f64,
    /// `None` = a plan that publishes no cap (a limit the source omits).
    pub cap: Option<f64>,
    pub unit: Unit,
    /// Optional money pair `(used, cap)` for a window whose allowance is
    /// published in two units at once (Qwen's credits beside their plan-dollar
    /// value): printed as `$x of $y used` right after the unit figure and
    /// before the reset. It inherits the window's source word, and no pair is
    /// printed when it is `None`.
    pub money: Option<(f64, f64)>,
    /// `None` = no reading at all.
    pub pct: Option<f64>,
    pub pct_source: PctSource,
    /// Preformatted countdown, with or without a leading `in ` ("28d 18h");
    /// the frame writes the preposition.
    pub reset: Option<String>,
    /// What to print in place of a missing reading: "no usage yet", "none on
    /// this plan (pay-as-you-go)".
    pub note: Option<String>,
    /// Draw a gauge for this row; the frame decides where (its own indented
    /// row, after the windows line) and drops it below 8 glyphs.
    pub bar: bool,
}

/// One model row: a name and its preformatted cells, in the table's column
/// order.
#[derive(Debug, Clone, Default)]
pub struct ModelRow {
    pub name: String,
    pub cells: Vec<String>,
}

/// A model table. `columns` labels every column, name first: `columns[0]` is
/// the name header and `columns[i + 1]` the header of `cells[i]`.
#[derive(Debug, Clone, Default)]
pub struct ModelTable {
    pub title: String,
    pub columns: Vec<String>,
    pub rows: Vec<ModelRow>,
}

/// One dashboard, before layout. Every field is source-forced: a binary fills
/// what its source publishes and leaves the rest `None`.
#[derive(Debug, Clone, Default)]
pub struct Frame {
    /// "Command Code" | "OpenCode Go" | "Volcengine ARK" | "OpenDesign" |
    /// "Qwen Cloud".
    pub title: String,
    /// "GOAT" | "Essential" | the ARK tier.
    pub plan: Option<String>,
    pub period_end: Option<String>,
    /// `[0]` is the headline window; the rest share one line beneath it.
    pub windows: Vec<WindowRow>,
    /// Preformatted period line: "512 turns · $14.74 · 3.2M tokens".
    pub summary: Option<String>,
    pub table: Option<ModelTable>,
    /// One fact each; the place for a source word the model cannot carry.
    pub footnotes: Vec<String>,
    /// Actionable only: a reason the reader can fix, with the command to run.
    pub error: Option<String>,
}

/// How to draw a frame.
#[derive(Debug, Clone)]
pub struct RenderOptions {
    /// Frame width in columns; `0` means no width is known and nothing wraps
    /// or gauges.
    pub width: usize,
    /// Emit SGR colour.
    pub colour: bool,
    /// `#`/`-` gauge glyphs instead of `━`/`╱`.
    pub ascii: bool,
    /// The gauge's natural glyph count (the `bar_width` term of the brief's
    /// `min(bar_width, 30, (width-2)/3)`); a caller with a configured bar
    /// width passes it here.
    pub bar_width: usize,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            width: 100,
            colour: false,
            ascii: false,
            bar_width: 20,
        }
    }
}

impl RenderOptions {
    /// Options for a frame `width` columns wide, everything else default.
    pub fn at(width: usize) -> Self {
        Self {
            width,
            ..Self::default()
        }
    }
}
