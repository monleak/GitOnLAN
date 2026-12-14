use std::fmt;

/// Lỗi đã biết thì giao diện map sang câu trong bộ chữ. Chi tiết Git giữ nguyên.
#[derive(Debug)]
pub enum AppError {
    DataNotWritable,
    GitMissing,
    GitBusy,
    GitFile,
    ForeignWork,
    NoAuthor,
    NothingToCommit,
    NotOnMain,
    NoShares,
    ShareUnreachable(String),
    ShareHasNewer(String),
    ShareHasHistory(String),
    Permission(String),
    Locked(crate::model::LockInfo),
    Conflict,
    BranchDirty,
    BranchExists,
    StalePreview,
    EmptyShare,
    ShareMissing(String),
    ShareOccupied(String),
    Nested(String),
    StopProtected,
    StopMissing,
    StopOutside,
    StopCovered(String),
    StopTracked,
    /// `{0}` là tên file, hoặc vài tên rồi số còn lại.
    FileHeld(String),
    Hunk,
    Cancelled,
    Git {
        code: i32,
        detail: String,
    },
    Message(String),
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DataNotWritable => write!(f, "data"),
            Self::GitMissing => write!(f, "git"),
            Self::GitBusy => write!(f, "git-busy"),
            Self::GitFile => write!(f, "git-file"),
            Self::ForeignWork => write!(f, "foreign"),
            Self::NoAuthor => write!(f, "author"),
            Self::NothingToCommit => write!(f, "nothing"),
            Self::NotOnMain => write!(f, "not-main"),
            Self::NoShares => write!(f, "no-shares"),
            Self::ShareUnreachable(s) => write!(f, "unreachable {s}"),
            Self::ShareHasNewer(s) => write!(f, "newer {s}"),
            Self::ShareHasHistory(s) => write!(f, "history {s}"),
            Self::Permission(s) => write!(f, "permission {s}"),
            Self::Locked(info) => write!(f, "locked {}", info.machine),
            Self::Conflict => write!(f, "conflict"),
            Self::BranchDirty => write!(f, "branch-dirty"),
            Self::BranchExists => write!(f, "branch-exists"),
            Self::StalePreview => write!(f, "stale"),
            Self::EmptyShare => write!(f, "empty-share"),
            Self::ShareMissing(s) => write!(f, "share-missing {s}"),
            Self::ShareOccupied(s) => write!(f, "share-files {s}"),
            Self::Nested(s) => write!(f, "nested {s}"),
            Self::StopProtected => write!(f, "stop-protected"),
            Self::StopMissing => write!(f, "stop-missing"),
            Self::StopOutside => write!(f, "stop-outside"),
            Self::StopCovered(rule) => write!(f, "stop-covered {rule}"),
            Self::StopTracked => write!(f, "stop-tracked"),
            Self::FileHeld(label) => write!(f, "file-held {label}"),
            Self::Hunk => write!(f, "hunk"),
            Self::Cancelled => write!(f, "cancelled"),
            Self::Git { code, detail } => write!(f, "git {code}: {detail}"),
            Self::Message(s) => write!(f, "{s}"),
        }
    }
}

impl From<std::io::Error> for AppError {
    fn from(err: std::io::Error) -> Self {
        Self::Message(err.to_string())
    }
}

impl AppError {
    /// Khoá câu đã biết. Lỗi lạ trả về None để giao diện hiện chi tiết Git.
    pub fn known_key<'a>(&'a self) -> Option<(&'static str, Vec<&'a str>)> {
        Some(match self {
            Self::DataNotWritable => ("err.data", vec![]),
            Self::GitMissing => ("err.no_git", vec![]),
            Self::GitBusy => ("err.git_busy", vec![]),
            Self::GitFile => ("err.git_file", vec![]),
            Self::ForeignWork => ("status.foreign", vec![]),
            Self::NoAuthor => ("err.no_author", vec![]),
            Self::NothingToCommit => ("err.nothing", vec![]),
            Self::NotOnMain => ("err.not_main", vec![]),
            Self::NoShares => ("err.no_shares", vec![]),
            Self::ShareUnreachable(s) => ("err.unreachable", vec![s.as_str()]),
            Self::ShareHasNewer(s) => ("err.newer", vec![s.as_str()]),
            Self::ShareHasHistory(s) => ("err.has_history", vec![s.as_str()]),
            Self::Permission(s) => ("err.permission", vec![s.as_str()]),
            Self::Locked(_) => ("err.locked", vec![]),
            Self::Conflict => ("err.conflict", vec![]),
            Self::BranchDirty => ("branch.dirty", vec![]),
            Self::BranchExists => ("branch.exists", vec![]),
            Self::StalePreview => ("pull.stale", vec![]),
            Self::EmptyShare => ("attach.empty", vec![]),
            Self::ShareMissing(_) => ("err.share_missing", vec![]),
            Self::ShareOccupied(s) => ("err.share_files", vec![s.as_str()]),
            Self::Nested(s) => ("open.root.ask", vec![s.as_str()]),
            Self::StopProtected => ("err.stop_protected", vec![]),
            Self::StopMissing => ("err.stop_missing", vec![]),
            Self::StopOutside => ("err.stop_outside", vec![]),
            Self::StopCovered(rule) => ("err.stop_covered", vec![rule.as_str()]),
            Self::StopTracked => ("err.stop_tracked", vec![]),
            Self::FileHeld(label) => ("err.file_held", vec![label.as_str()]),
            Self::Hunk => ("err.hunk", vec![]),
            Self::Cancelled => ("err.cancelled", vec![]),
            Self::Git { .. } | Self::Message(_) => return None,
        })
    }

    pub fn detail(&self) -> Option<&str> {
        match self {
            Self::Git { detail, .. } if !detail.trim().is_empty() => Some(detail.as_str()),
            Self::Message(s) if !s.trim().is_empty() => Some(s.as_str()),
            _ => None,
        }
    }
}
