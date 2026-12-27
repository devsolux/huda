//! The notes of one release, as `build.rs` bundles them and the About window shows them. They are
//! already taken apart, so the app holds no Markdown, no link's destination and no other release.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    pub version: String,
    /// The day as the changelog writes it, YYYY-MM-DD. It is never a moment in a time zone.
    pub date: Option<String>,
    pub blocks: Vec<Block>,
}

/// One paragraph, heading, stretch of code or line, in reading order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Block {
    pub kind: Kind,
    /// How many lists and quotations it is in.
    pub depth: usize,
    /// What stands before the first block of a list's entry: a bullet or a number.
    pub marker: Option<String>,
    pub spans: Vec<Span>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Heading(usize),
    Text,
    Code,
    Rule,
}

/// Words in one style.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    pub text: String,
    pub strong: bool,
    pub emphasis: bool,
    pub code: bool,
}
