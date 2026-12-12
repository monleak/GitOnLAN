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
    pub fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Fix,
            2 => Self::Ui,
            3 => Self::Other,
            _ => Self::Feature,
        }
    }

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

impl FileStatus {
    pub fn key(self) -> &'static str {
        match self {
            Self::Added => "changes.added",
            Self::Modified => "changes.modified",
            Self::Deleted => "changes.deleted",
        }
    }
}

#[derive(Clone, Debug)]
pub struct WorkFile {
    pub path: String,
    pub status: FileStatus,
    pub local_only: bool,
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
    Unrelated,
    Locked(LockInfo),
    Failed(String),
}

impl ShareOutcome {
    pub fn label_key(&self) -> &'static str {
        match self {
            Self::Pushed => "shares.push.ok",
            Self::Unreachable => "shares.push.unreachable",
            Self::Newer => "shares.push.newer",
            Self::Empty => "shares.push.empty",
            Self::Unrelated => "shares.push.unrelated",
            Self::Locked(_) => "shares.push.locked",
            Self::Failed(_) => "err.unknown",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Relation {
    Match,
    ShareNewer,
    LocalNewer,
    Diverged,
    Empty,
    Unrelated,
}

impl Relation {
    pub fn counts(self) -> bool {
        matches!(self, Self::Match | Self::ShareNewer | Self::LocalNewer | Self::Diverged)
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

#[derive(Clone, Debug)]
pub struct DiffText {
    pub binary: bool,
    pub text: String,
    pub hidden_lines: usize,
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
