//! What a query is expected to read, and the limit on what it may be billed for.

use crate::format::bytes;

/// 100 GB, the limit until the user chooses another.
pub const DEFAULT_LIMIT: u64 = 100 << 30;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Accuracy {
    Exact,
    AtMost,
    AtLeast,
    #[default]
    Unknown,
}

/// What a dry run answered.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Estimate {
    /// None when nothing was said. Never taken for zero.
    pub bytes: Option<u64>,
    pub accuracy: Accuracy,
    /// `SELECT`, `UPDATE`, `SCRIPT` and so on.
    pub statement: String,
    pub fields: Vec<super::Field>,
    pub location: Option<String>,
}

impl Accuracy {
    pub fn from_wire(text: &str) -> Self {
        match text {
            "PRECISE" => Self::Exact,
            "UPPER_BOUND" => Self::AtMost,
            "LOWER_BOUND" => Self::AtLeast,
            _ => Self::Unknown,
        }
    }
}

impl Estimate {
    /// The line under the editor.
    pub fn words(&self) -> String {
        let how = match self.accuracy {
            Accuracy::Exact => "Reads",
            Accuracy::AtMost => "Reads at most",
            Accuracy::AtLeast => "Reads at least",
            Accuracy::Unknown => "",
        };
        match self.bytes {
            Some(n) if !how.is_empty() => format!("{how} {}", bytes(n)),
            _ => "How much it reads is not known".into(),
        }
    }

    /// Whether Run has to ask first.
    pub fn over(&self, limit: u64) -> bool {
        self.bytes.is_some_and(|n| n > limit)
    }
}

/// The limit of a run that the user agreed to after seeing this many bytes.
pub fn confirmed_limit(bytes: u64) -> u64 {
    ((bytes >> 30) + 1).saturating_mul(1 << 30)
}
