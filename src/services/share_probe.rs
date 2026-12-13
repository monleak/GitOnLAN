use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use crate::util::{is_unc, share_host};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderState {
    Missing,
    Empty,
    Occupied,
    Repo,
    Denied,
    Unknown,
}

pub fn can_reach(share: &str) -> bool {
    if !is_unc(share) {
        return true;
    }
    let host = share_host(share);
    if host.is_empty() {
        return false;
    }
    probe_host(&host)
}

fn probe_host(host: &str) -> bool {
    let host = host.to_string();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let ok = host_answers(&host);
        let _ = tx.send(ok);
    });
    rx.recv_timeout(Duration::from_secs(3)).unwrap_or(false)
}

fn host_answers(host: &str) -> bool {
    let Ok(addrs) = format!("{host}:445").to_socket_addrs() else {
        return false;
    };
    for addr in addrs {
        if TcpStream::connect_timeout(&addr, Duration::from_secs(2)).is_ok() {
            return true;
        }
    }
    false
}

/// Thư mục còn trên đĩa hay không. Máy bật không có nghĩa là đường dẫn còn.
pub fn folder_state(share: &str) -> FolderState {
    let share = share.trim().to_string();
    if share.is_empty() {
        return FolderState::Missing;
    }
    if !is_unc(&share) {
        return folder_state_now(&share);
    }
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(folder_state_now(&share));
    });
    rx.recv_timeout(Duration::from_secs(3))
        .unwrap_or(FolderState::Unknown)
}

fn folder_state_now(share: &str) -> FolderState {
    let path = Path::new(share);
    match std::fs::metadata(path) {
        Ok(meta) if meta.is_dir() => dir_state(path),
        Ok(_) => FolderState::Occupied,
        Err(err) if missing_error(&err) => FolderState::Missing,
        Err(err) if err.kind() == std::io::ErrorKind::PermissionDenied => FolderState::Denied,
        Err(_) => FolderState::Unknown,
    }
}

fn dir_state(path: &Path) -> FolderState {
    if path.join("HEAD").is_file() && path.join("objects").is_dir() && path.join("refs").is_dir() {
        return FolderState::Repo;
    }
    match std::fs::read_dir(path) {
        Ok(mut entries) => {
            if entries.next().is_none() {
                FolderState::Empty
            } else {
                FolderState::Occupied
            }
        }
        Err(err) if err.kind() == std::io::ErrorKind::PermissionDenied => FolderState::Denied,
        Err(_) => FolderState::Unknown,
    }
}

fn missing_error(err: &std::io::Error) -> bool {
    err.kind() == std::io::ErrorKind::NotFound
        || matches!(err.raw_os_error(), Some(2 | 3 | 53 | 64 | 67))
}

#[cfg(test)]
mod tests {
    use super::FolderState;

    #[test]
    fn folder_state_splits_a_deleted_path_from_an_empty_dir() {
        let root = std::env::temp_dir().join(format!(
            "gitonlan-folder-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let missing = root.join("gone.git");
        assert_eq!(
            super::folder_state(&missing.to_string_lossy()),
            FolderState::Missing
        );
        let empty = root.join("blank");
        std::fs::create_dir_all(&empty).unwrap();
        assert_eq!(
            super::folder_state(&empty.to_string_lossy()),
            FolderState::Empty
        );
        let occupied = root.join("files");
        std::fs::create_dir_all(&occupied).unwrap();
        std::fs::write(occupied.join("note.txt"), "x").unwrap();
        assert_eq!(
            super::folder_state(&occupied.to_string_lossy()),
            FolderState::Occupied
        );
        let repo = root.join("bare.git");
        std::fs::create_dir_all(repo.join("objects")).unwrap();
        std::fs::create_dir_all(repo.join("refs")).unwrap();
        std::fs::write(repo.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        assert_eq!(
            super::folder_state(&repo.to_string_lossy()),
            FolderState::Repo
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
