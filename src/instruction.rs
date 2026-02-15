/// Instruction types — the data model for YAML/JSON instruction files.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Top-level instruction file.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstructionFile {
    /// Instruction format version
    pub version: String,

    /// Target XML file path
    pub target: String,

    /// Optional variable substitution map
    #[serde(default)]
    pub variables: HashMap<String, String>,

    /// List of operations to apply
    pub operations: Vec<Operation>,
}

/// A single operation to perform on the XML.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Operation {
    /// Operation type
    pub action: Action,

    /// Target path (predicate or index-based)
    #[serde(default)]
    pub path: String,

    /// New value (for SET)
    pub value: Option<String>,

    /// Element content to add (for ADD) — maps child element names to values
    pub content: Option<serde_json::Value>,

    /// Insert position: auto, end, start, before, after
    pub position: Option<String>,

    /// Old value for REPLACE
    pub old_value: Option<String>,

    /// New value for REPLACE
    pub new_value: Option<String>,

    /// Match type for REPLACE (exact, regex, contains)
    pub match_type: Option<String>,

    /// New element name (for RENAME)
    pub new_name: Option<String>,

    /// Source path (for MOVE)
    pub from_path: Option<String>,

    /// Destination path (for MOVE)
    pub to_path: Option<String>,

    /// Expected current value (for conflict detection)
    pub expect_current: Option<String>,

    /// Safety flag for REMOVE
    pub confirm: Option<bool>,

    /// Human-readable description
    pub description: Option<String>,

    /// Conditional execution
    pub condition: Option<Condition>,
}

/// Supported operation types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Set,
    Add,
    Remove,
    Replace,
    Rename,
    Move,
}

/// Conditional execution criteria.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Condition {
    /// Path to check
    pub path: String,

    /// Expected value
    pub equals: Option<String>,

    /// Contains check
    pub contains: Option<String>,
}

impl std::fmt::Display for Action {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Action::Set => write!(f, "SET"),
            Action::Add => write!(f, "ADD"),
            Action::Remove => write!(f, "REMOVE"),
            Action::Replace => write!(f, "REPLACE"),
            Action::Rename => write!(f, "RENAME"),
            Action::Move => write!(f, "MOVE"),
        }
    }
}
