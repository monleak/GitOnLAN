use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use windows::Win32::Foundation::{
    CloseHandle, ERROR_FILE_EXISTS, ERROR_SHARING_VIOLATION, GENERIC_READ, GENERIC_WRITE, HANDLE,
};
use windows::Win32::Storage::FileSystem::{
    CREATE_NEW, CreateFileW, DeleteFileW, FILE_ATTRIBUTE_NORMAL, FILE_BEGIN, FILE_SHARE_READ,
    FILE_SHARE_WRITE, OPEN_EXISTING, ReadFile, SetEndOfFile, SetFilePointer, WriteFile,
};
use windows::core::PCWSTR;

use crate::error::AppError;
use crate::model::LockInfo;
use crate::util::{self, wide_path};

pub struct ShareLock {
    handle: HANDLE,
    path: PathBuf,
    stop: Sender<()>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for ShareLock {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        unsafe {
            let _ = CloseHandle(self.handle);
            let wide = wide_path(&self.path);
            let _ = DeleteFileW(PCWSTR(wide.as_ptr()));
        }
    }
}

pub fn lock_path(share: &str) -> PathBuf {
    let os_path = util::to_git_url(share).replace('/', "\\");
    PathBuf::from(os_path).join("gitonlan.lock")
}

pub fn try_acquire(share: &str, machine: &str, user: &str) -> Result<ShareLock, AppError> {
    let path = lock_path(share);
    let wide = wide_path(&path);
    let handle = unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            GENERIC_READ.0 | GENERIC_WRITE.0,
            FILE_SHARE_READ,
            None,
            CREATE_NEW,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
    };
    let handle = match handle {
        Ok(handle) => handle,
        Err(err) => {
            let code = win32_code(&err);
            if code == ERROR_FILE_EXISTS.0 || code == ERROR_SHARING_VIOLATION.0 {
                let info = read(share).unwrap_or(LockInfo {
                    machine: String::new(),
                    user: String::new(),
                    started: String::new(),
                    heartbeat: String::new(),
                });
                return Err(AppError::Locked(info));
            }
            return Err(AppError::Message(err.to_string()));
        }
    };
    let now = util::now_rfc3339();
    let info = LockInfo {
        machine: machine.to_string(),
        user: user.to_string(),
        started: now.clone(),
        heartbeat: now,
    };
    if let Err(err) = write_handle(handle, &info) {
        unsafe {
            let _ = CloseHandle(handle);
            let _ = DeleteFileW(PCWSTR(wide.as_ptr()));
        }
        return Err(AppError::Message(err.to_string()));
    }
    let shared = Arc::new(Mutex::new(info));
    let (stop, rx) = mpsc::channel();
    let thread_info = shared.clone();
    let raw_handle = handle.0 as usize;
    let thread = thread::spawn(move || {
        let handle = HANDLE(raw_handle as *mut core::ffi::c_void);
        loop {
            match rx.recv_timeout(Duration::from_secs(5)) {
                Ok(_) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    let mut guard = thread_info.lock().unwrap_or_else(|err| err.into_inner());
                    guard.heartbeat = util::now_rfc3339();
                    let snapshot = guard.clone();
                    drop(guard);
                    let _ = write_handle(handle, &snapshot);
                }
            }
        }
    });
    let _ = shared;
    Ok(ShareLock {
        handle,
        path,
        stop,
        thread: Some(thread),
    })
}

pub fn read(share: &str) -> Option<LockInfo> {
    let path = lock_path(share);
    if !path.exists() {
        return None;
    }
    let wide = wide_path(&path);
    let handle = unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            GENERIC_READ.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
        .ok()?
    };
    let bytes = unsafe {
        let mut buf = vec![0u8; 4096];
        let mut read = 0u32;
        let ok = ReadFile(handle, Some(&mut buf), Some(&mut read), None);
        let _ = CloseHandle(handle);
        if ok.is_err() {
            return None;
        }
        buf.truncate(read as usize);
        buf
    };
    serde_json::from_slice(&bytes).ok()
}

pub fn break_lock(share: &str) -> Result<(), AppError> {
    let path = lock_path(share);
    if !path.exists() {
        return Ok(());
    }
    let wide = wide_path(&path);
    unsafe {
        DeleteFileW(PCWSTR(wide.as_ptr())).map_err(|err| {
            if win32_code(&err) == ERROR_SHARING_VIOLATION.0 {
                AppError::Message("held".into())
            } else {
                AppError::Message(err.to_string())
            }
        })
    }
}

pub fn signal_alive(previous: &str, current: &str, same_for: Duration) -> Signal {
    if previous.is_empty() {
        return Signal::Checking;
    }
    if previous != current {
        Signal::Alive
    } else if same_for >= Duration::from_secs(30) {
        Signal::Stale
    } else {
        Signal::Checking
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Signal {
    Checking,
    Alive,
    Stale,
}

fn win32_code(err: &windows::core::Error) -> u32 {
    let code = err.code().0 as u32;
    if code & 0xFFFF_0000 == 0x8007_0000 {
        code & 0xFFFF
    } else {
        code
    }
}

fn write_handle(handle: HANDLE, info: &LockInfo) -> Result<(), AppError> {
    let mut bytes =
        serde_json::to_vec_pretty(info).map_err(|err| AppError::Message(err.to_string()))?;
    bytes.push(b'\n');
    unsafe {
        SetFilePointer(handle, 0, None, FILE_BEGIN);
        let mut written = 0u32;
        WriteFile(handle, Some(&bytes), Some(&mut written), None)
            .map_err(|err| AppError::Message(err.to_string()))?;
        SetEndOfFile(handle).map_err(|err| AppError::Message(err.to_string()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn second_create_sees_the_holder() {
        let dir = std::env::temp_dir().join(format!("gitonlan-lock-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let share = dir.to_string_lossy().to_string();
        let held = try_acquire(&share, "PC-01", "A").unwrap();
        let err = match try_acquire(&share, "PC-02", "B") {
            Err(err) => err,
            Ok(lock) => {
                drop(lock);
                panic!("khóa thứ hai không được tạo");
            }
        };
        assert!(matches!(err, AppError::Locked(_)));
        let info = read(&share).unwrap();
        assert_eq!(info.machine, "PC-01");
        assert!(break_lock(&share).is_err());
        drop(held);
        assert!(read(&share).is_none());
        let again = try_acquire(&share, "PC-02", "B").unwrap();
        drop(again);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stale_signal_needs_thirty_seconds() {
        assert_eq!(
            signal_alive("", "a", Duration::from_secs(1)),
            Signal::Checking
        );
        assert_eq!(
            signal_alive("a", "b", Duration::from_secs(1)),
            Signal::Alive
        );
        assert_eq!(
            signal_alive("a", "a", Duration::from_secs(10)),
            Signal::Checking
        );
        assert_eq!(
            signal_alive("a", "a", Duration::from_secs(30)),
            Signal::Stale
        );
        let _ = Instant::now();
    }
}
