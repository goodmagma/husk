//! Types shared by the scanner, the reports and the user interfaces.

use serde::{Deserialize, Serialize};

/// A hint that a program is present on the system.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Evidence {
    pub name: String,
    pub source: String,
    pub publisher: String,
    pub location: String,
    /// The name counts only as an exact match (executables, processes).
    pub exact_only: bool,
    /// Used only by the dictionary, not by the name heuristic: portable program folders would
    /// otherwise match themselves.
    pub dict_only: bool,
}

impl Evidence {
    pub fn new(name: impl Into<String>, source: impl Into<String>) -> Self {
        Evidence { name: name.into(), source: source.into(), ..Default::default() }
    }

    pub fn publisher(mut self, publisher: impl Into<String>) -> Self {
        self.publisher = publisher.into();
        self
    }

    pub fn location(mut self, location: impl Into<String>) -> Self {
        self.location = location.into();
        self
    }

    pub fn exact_only(mut self) -> Self {
        self.exact_only = true;
        self
    }

    pub fn dict_only(mut self) -> Self {
        self.dict_only = true;
        self
    }
}

/// The classification of a scanned folder or file group.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Orphan,
    Disposable,
    Suspect,
    Portable,
    Shared,
    Associated,
    Ignored,
}

impl Status {
    /// The display order of the statuses.
    pub const ALL: [Status; 7] = [
        Status::Orphan,
        Status::Disposable,
        Status::Suspect,
        Status::Portable,
        Status::Shared,
        Status::Associated,
        Status::Ignored,
    ];

    /// The statuses listed by default in the text report.
    pub const DEFAULT_LISTED: [Status; 5] =
        [Status::Orphan, Status::Disposable, Status::Suspect, Status::Portable, Status::Shared];

    pub fn as_str(self) -> &'static str {
        match self {
            Status::Orphan => "orphan",
            Status::Disposable => "disposable",
            Status::Suspect => "suspect",
            Status::Portable => "portable",
            Status::Shared => "shared",
            Status::Associated => "associated",
            Status::Ignored => "ignored",
        }
    }

    /// The status in reports and user interfaces.
    pub fn label(self) -> &'static str {
        match self {
            Status::Orphan => "Likely orphan",
            Status::Disposable => "Disposable files",
            Status::Suspect => "No program, but recently used",
            Status::Portable => "Possible portable program",
            Status::Shared => "Shared folder",
            Status::Associated => "Belongs to a program",
            Status::Ignored => "System / ignored",
        }
    }

    /// The plural heading of the status in lists.
    pub fn title(self) -> &'static str {
        match self {
            Status::Orphan => "Likely orphans",
            Status::Disposable => "Disposable files (logs, crash dumps)",
            Status::Suspect => "No program, but recently used",
            Status::Portable => "Possible portable programs",
            Status::Shared => "Shared folders",
            Status::Associated => "Folders that belong to a program",
            Status::Ignored => "System / ignored folders",
        }
    }

    pub fn parse(s: &str) -> Option<Status> {
        Status::ALL.into_iter().find(|st| st.as_str() == s)
    }

    /// The position in [`Status::ALL`].
    pub fn order(self) -> usize {
        self as usize
    }
}

/// What the content of a dictionary path is, in reports and user interfaces.
pub fn kind_label(kind: &str) -> &str {
    match kind {
        "models" => "Models",
        "cache" => "Cache",
        "config" => "Configuration",
        "data" => "User data (!)",
        "app" => "Program",
        "logs" => "Logs",
        "dump" => "Crash dump",
        other => other,
    }
}

/// The kinds of files that can be deleted even if their program is installed.
pub fn is_disposable_kind(kind: &str) -> bool {
    kind == "logs" || kind == "dump"
}

/// What a finding describes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemType {
    Folder,
    /// One file, or a group of files matching a pattern.
    Files,
}

impl ItemType {
    pub fn as_str(self) -> &'static str {
        match self {
            ItemType::Folder => "folder",
            ItemType::Files => "files",
        }
    }
}

/// How a finding was classified.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    /// Not classified (ignored folders).
    #[serde(rename = "")]
    None,
    Dictionary,
    Heuristic,
}

impl Origin {
    pub fn as_str(self) -> &'static str {
        match self {
            Origin::None => "",
            Origin::Dictionary => "dictionary",
            Origin::Heuristic => "heuristic",
        }
    }
}

/// A scanned folder, or a file or group of files ([`ItemType::Files`]: `path` is then the file or
/// a pattern such as `C:\Users\me\jcef_*.log`).
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    #[serde(rename = "type")]
    pub item_type: ItemType,
    pub path: String,
    pub area: String,
    pub size: u64,
    pub files: u64,
    /// Unix seconds; 0 when unknown.
    pub last_write: i64,
    pub status: Status,
    /// The program or entry the finding belongs to, and how it was found.
    #[serde(rename = "match")]
    pub matched: String,
    pub source: Origin,
    /// The dictionary `kind` (`cache`, `data`, ...).
    pub kind: String,
    pub details: String,
}

/// An environment variable, or one entry of a list variable such as PATH, that should be
/// reviewed.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvIssue {
    /// `user`, `system` or `process`.
    pub scope: String,
    /// The name of the variable (`PATH`, `JAVA_HOME`).
    pub variable: String,
    /// The value, or the entry of a list, as written in the variable.
    pub entry: String,
    /// The entry with its variables expanded, when it is a path.
    pub expanded: String,
    pub problem: String,
    pub details: String,
}
