use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Language {
    Vi,
    Zh,
    En,
}

impl Language {
    pub fn code(self) -> &'static str {
        match self {
            Self::Vi => "vi",
            Self::Zh => "zh-CN",
            Self::En => "en",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "zh-CN" | "zh" => Self::Zh,
            "en" => Self::En,
            _ => Self::Vi,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Vi => 0,
            Self::Zh => 1,
            Self::En => 2,
        }
    }

    pub fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Zh,
            2 => Self::En,
            _ => Self::Vi,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CommitKind {
    Feature,
    Fix,
    Ui,
    Other,
}

impl CommitKind {
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Feature => "form.type.feature",
            Self::Fix => "form.type.fix",
            Self::Ui => "form.type.ui",
            Self::Other => "form.type.other",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileStatus {
    Added,
    Modified,
    Deleted,
}

#[derive(Clone, Debug)]
pub struct WorkFile {
    pub path: String,
    pub status: FileStatus,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct LockInfo {
    pub machine: String,
    pub user: String,
    pub started: String,
    pub heartbeat: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LockAction {
    Wait,
    Skip,
    Break,
}

#[derive(Clone, Debug)]
pub enum ShareOutcome {
    Pushed,
    Unreachable,
    Newer,
    Empty,
    Missing,
    Occupied,
    Unrelated,
    Locked(LockInfo),
    Cancelled,
    Failed(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Presence {
    Reachable,
    Unreachable,
    Missing,
    Denied,
    Failed,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Relation {
    Match,
    ShareNewer,
    LocalNewer,
    Diverged,
    Empty,
    Unrelated,
    Occupied,
}

impl Relation {
    pub fn counts(self) -> bool {
        matches!(
            self,
            Self::Match | Self::ShareNewer | Self::LocalNewer | Self::Diverged
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AttachGroup {
    OnlyLocal,
    OnlyShare,
    Both,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ConflictKind {
    Merge,
    StashPop,
    Revert,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Mine,
    Theirs,
    Manual,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DiffKind {
    Add,
    Del,
    Ctx,
    Hunk,
    Gap,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffLine {
    pub kind: DiffKind,
    pub text: String,
    pub old_no: Option<u32>,
    pub new_no: Option<u32>,
    /// Chỉ số hunk trong `git diff`, để bỏ đúng đoạn đó. `None` với dòng không thuộc hunk.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hunk: Option<u32>,
}

#[derive(Clone, Debug)]
pub struct DiffText {
    pub binary: bool,
    pub text: String,
    pub hidden_lines: usize,
    pub lines: Vec<DiffLine>,
    /// `left` hoặc `right` khi phía đó không có file. Rỗng khi so hai phía.
    pub missing: String,
}

#[derive(Clone, Debug)]
pub struct RepoInfo {
    pub has_commit: bool,
    pub branch: String,
    pub conflict: Option<ConflictKind>,
    pub conflict_count: usize,
    #[allow(dead_code)]
    pub missing_main: bool,
    pub detached: bool,
    pub foreign: bool,
    pub pull_stash: bool,
}

impl Default for RepoInfo {
    fn default() -> Self {
        Self {
            has_commit: false,
            branch: String::new(),
            conflict: None,
            conflict_count: 0,
            missing_main: false,
            detached: false,
            foreign: false,
            pull_stash: false,
        }
    }
}

pub const DIFF_LINE_CAP: usize = 5000;

pub const IGNORE_PATTERNS: &[&str] = &[
    "bin/",
    "obj/",
    "Exe/",
    ".vs/",
    "*.user",
    "*.suo",
    "TestResults/",
    "*.log",
    "*.pdb",
    "*.cache",
    "UpgradeLog*.htm",
    "_UpgradeReport_Files/",
    "packages/",
];
