use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::FILETIME;
use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::Storage::FileSystem::MOVEFILE_REPLACE_EXISTING;
use windows::Win32::Storage::FileSystem::MoveFileExW;
use windows::Win32::System::SystemInformation::{
    ComputerNameNetBIOS, GetComputerNameExW, GetLocalTime,
};
use windows::Win32::System::SystemServices::{TIME_ZONE_ID_DAYLIGHT, TIME_ZONE_ID_STANDARD};
use windows::Win32::System::Threading::{CreateMutexW, MUTEX_ALL_ACCESS, OpenMutexW};
use windows::Win32::System::Time::{
    FileTimeToSystemTime, GetTimeZoneInformation, SystemTimeToFileTime,
    SystemTimeToTzSpecificLocalTime, TIME_ZONE_INFORMATION,
};
use windows::core::PCWSTR;

use crate::error::AppError;
use crate::model::{DiffKind, DiffLine, Language};
use crate::paths::AppPaths;

const GITCONFIG: &str = "[safe]\n\tdirectory = *\n";

pub fn write_gitconfig(paths: &AppPaths) -> Result<(), AppError> {
    let current = fs::read(&paths.gitconfig).ok();
    if current.as_deref() == Some(GITCONFIG.as_bytes()) {
        return Ok(());
    }
    let tmp = paths.data.join("gitonlan.gitconfig.tmp");
    atomic_write(&paths.gitconfig, &tmp, GITCONFIG.as_bytes())
        .map_err(|_| AppError::DataNotWritable)
}

pub fn atomic_write(dest: &Path, tmp: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(tmp, bytes)?;
    let from = wide_path(tmp);
    let to = wide_path(dest);
    unsafe {
        MoveFileExW(
            PCWSTR(from.as_ptr()),
            PCWSTR(to.as_ptr()),
            MOVEFILE_REPLACE_EXISTING,
        )
        .map_err(|err| io::Error::other(err.to_string()))?;
    }
    Ok(())
}

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn wide_path(path: &Path) -> Vec<u16> {
    let raw = path.to_string_lossy().replace('/', "\\");
    let prefixed = if raw.starts_with(r"\\?\") {
        raw
    } else if let Some(rest) = raw.strip_prefix(r"\\") {
        format!(r"\\?\UNC\{rest}")
    } else {
        format!(r"\\?\{raw}")
    };
    wide(&prefixed)
}

pub fn computer_name() -> String {
    unsafe {
        let mut len = 0u32;
        let _ = GetComputerNameExW(ComputerNameNetBIOS, None, &mut len);
        if len == 0 {
            return "PC".into();
        }
        let mut buf = vec![0u16; len as usize];
        let query = GetComputerNameExW(
            ComputerNameNetBIOS,
            Some(windows::core::PWSTR(buf.as_mut_ptr())),
            &mut len,
        );
        if query.is_err() {
            return "PC".into();
        }
        let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let name = String::from_utf16_lossy(&buf[..n]);
        if name.is_empty() { "PC".into() } else { name }
    }
}

pub fn default_language() -> Language {
    unsafe {
        let id = GetUserDefaultUILanguage() as u32;
        match id & 0x3ff {
            0x2a => Language::Vi,
            0x04 => Language::Zh,
            0x09 => Language::En,
            _ => Language::Vi,
        }
    }
}

pub fn acquire_app_mutex(root: &Path) -> bool {
    let name = mutex_name(root);
    let wide_name = wide(&name);
    unsafe {
        if let Ok(existing) = OpenMutexW(MUTEX_ALL_ACCESS, false, PCWSTR(wide_name.as_ptr())) {
            let _ = windows::Win32::Foundation::CloseHandle(existing);
            return false;
        }
        match CreateMutexW(None, true, PCWSTR(wide_name.as_ptr())) {
            Ok(handle) => {
                let already = windows::Win32::Foundation::GetLastError()
                    == windows::Win32::Foundation::ERROR_ALREADY_EXISTS;
                if already {
                    let _ = windows::Win32::Foundation::CloseHandle(handle);
                    false
                } else {
                    // HANDLE là bản sao. Không gọi CloseHandle nên mutex sống đến khi tiến trình tắt.
                    held_mutexes()
                        .lock()
                        .unwrap_or_else(|err| err.into_inner())
                        .push(handle.0 as isize);
                    true
                }
            }
            Err(_) => true,
        }
    }
}

fn held_mutexes() -> &'static std::sync::Mutex<Vec<isize>> {
    static HELD: std::sync::Mutex<Vec<isize>> = std::sync::Mutex::new(Vec::new());
    &HELD
}

fn mutex_name(root: &Path) -> String {
    let normalized = root
        .canonicalize()
        .unwrap_or_else(|_| root.to_path_buf())
        .to_string_lossy()
        .to_lowercase();
    let digest = sha256(normalized.as_bytes());
    format!("Local\\GitOnLAN-{}", hex_encode(&digest[..8]))
}

pub fn now_rfc3339() -> String {
    unsafe {
        let local = GetLocalTime();
        let mut tz = TIME_ZONE_INFORMATION::default();
        let kind = GetTimeZoneInformation(&mut tz);
        let mut bias = tz.Bias;
        if kind == TIME_ZONE_ID_DAYLIGHT {
            bias += tz.DaylightBias;
        } else if kind == TIME_ZONE_ID_STANDARD {
            bias += tz.StandardBias;
        }
        let offset = -bias;
        let sign = if offset >= 0 { '+' } else { '-' };
        let abs = offset.abs();
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}{sign}{:02}:{:02}",
            local.wYear,
            local.wMonth,
            local.wDay,
            local.wHour,
            local.wMinute,
            local.wSecond,
            abs / 60,
            abs % 60
        )
    }
}

pub fn stamp_now() -> String {
    unsafe {
        let local = GetLocalTime();
        format!(
            "{:04}{:02}{:02}{:02}{:02}{:02}",
            local.wYear, local.wMonth, local.wDay, local.wHour, local.wMinute, local.wSecond
        )
    }
}

pub fn format_local_time(iso: &str) -> String {
    let Some((utc, _)) = parse_iso_to_utc(iso) else {
        return iso.to_string();
    };
    unsafe {
        let mut local = windows::Win32::Foundation::SYSTEMTIME::default();
        if SystemTimeToTzSpecificLocalTime(None, &utc, &mut local).is_err() {
            return iso.to_string();
        }
        format!(
            "{:02}/{:02} {:02}:{:02}",
            local.wDay, local.wMonth, local.wHour, local.wMinute
        )
    }
}

fn parse_iso_to_utc(iso: &str) -> Option<(windows::Win32::Foundation::SYSTEMTIME, i32)> {
    let (date, time_zone) = iso.split_once('T')?;
    let mut date_parts = date.split('-');
    let year: u16 = date_parts.next()?.parse().ok()?;
    let month: u16 = date_parts.next()?.parse().ok()?;
    let day: u16 = date_parts.next()?.parse().ok()?;
    let time_zone = time_zone.trim();
    let (time, offset) = if let Some(rest) = time_zone.strip_suffix('Z') {
        (rest, 0)
    } else if let Some(idx) = time_zone.rfind(['+', '-']) {
        let (time, off) = time_zone.split_at(idx);
        let sign = if off.starts_with('-') { -1 } else { 1 };
        let off = off.trim_start_matches(['+', '-']);
        let mut bits = off.split(':');
        let hours: i32 = bits.next()?.parse().ok()?;
        let mins: i32 = bits.next().unwrap_or("0").parse().ok()?;
        (time, sign * (hours * 60 + mins))
    } else {
        (time_zone, 0)
    };
    let mut clock = time.split(':');
    let hour: u16 = clock.next()?.parse().ok()?;
    let minute: u16 = clock.next()?.parse().ok()?;
    let second: u16 = clock
        .next()
        .unwrap_or("0")
        .trim_end_matches(|c: char| !c.is_ascii_digit())
        .parse()
        .unwrap_or(0);
    let mut st = windows::Win32::Foundation::SYSTEMTIME {
        wYear: year,
        wMonth: month,
        wDay: day,
        wHour: hour,
        wMinute: minute,
        wSecond: second,
        ..Default::default()
    };
    add_minutes(&mut st, -offset);
    Some((st, offset))
}

fn add_minutes(st: &mut windows::Win32::Foundation::SYSTEMTIME, minutes: i32) {
    unsafe {
        let mut ft = FILETIME::default();
        if SystemTimeToFileTime(st, &mut ft).is_err() {
            return;
        }
        let ticks = ((ft.dwHighDateTime as u64) << 32) | ft.dwLowDateTime as u64;
        let delta = (minutes as i64) * 60 * 10_000_000;
        let ticks = ticks.wrapping_add(delta as u64);
        ft.dwLowDateTime = ticks as u32;
        ft.dwHighDateTime = (ticks >> 32) as u32;
        let _ = FileTimeToSystemTime(&ft, st);
    }
}

pub fn is_unc(value: &str) -> bool {
    let value = value.trim();
    value.starts_with("\\\\") || value.starts_with("//")
}

pub fn tidy_share_path(path: &str) -> String {
    let mut text = path.trim().replace('/', "\\");
    if let Some(rest) = text.strip_prefix(r"\\?\") {
        text = if let Some(unc) = rest.strip_prefix(r"UNC\") {
            format!(r"\\{unc}")
        } else {
            rest.to_string()
        };
    }
    while text.len() > 3 && text.ends_with('\\') {
        text.pop();
    }
    text
}

/// Ổ chung là một thư mục. File hoặc thư mục `.git` nằm trong thư mục đó thì lưu thư mục cha.
/// Thư mục bare tên `ten.git` giữ nguyên.
pub fn share_folder(path: &str) -> String {
    let text = tidy_share_path(path);
    let bytes = text.as_bytes();
    const SUFFIX: &[u8] = br"\.git";
    if bytes.len() <= SUFFIX.len()
        || !bytes[bytes.len() - SUFFIX.len()..].eq_ignore_ascii_case(SUFFIX)
    {
        return text;
    }
    let parent = &text[..bytes.len() - SUFFIX.len()];
    if parent.is_empty() || parent.ends_with(':') {
        return text;
    }
    parent.to_string()
}

pub fn to_git_url(value: &str) -> String {
    let raw = value.trim().replace('\\', "/");
    let raw = raw.trim_end_matches('/').to_string();
    if let Some(rest) = raw.strip_prefix("//?/") {
        if let Some(unc) = rest.strip_prefix("UNC/") {
            return format!("//{unc}");
        }
    }
    raw
}

pub fn share_host(value: &str) -> String {
    let url = to_git_url(value);
    url.strip_prefix("//")
        .and_then(|rest| rest.split('/').next())
        .unwrap_or("")
        .to_string()
}

pub fn share_id(value: &str) -> String {
    hex_encode(&sha256(to_git_url(value).as_bytes())[..8])
}

pub fn share_ref(value: &str) -> String {
    format!("refs/gitonlan/shares/{}/main", share_id(value))
}

pub fn rel_slash(path: &str) -> String {
    path.replace('\\', "/").trim_start_matches('/').to_string()
}

pub fn same_rel(left: &str, right: &str) -> bool {
    rel_slash(left).eq_ignore_ascii_case(&rel_slash(right))
}

pub fn project_join(project: &Path, rel: &str) -> PathBuf {
    let mut out = project.to_path_buf();
    for part in rel_slash(rel).split('/') {
        if part.is_empty() || part == "." || part == ".." {
            continue;
        }
        out.push(part);
    }
    out
}

#[cfg(test)]
pub fn remove_dir_force(path: &Path) -> io::Result<()> {
    if !path.exists() {
        return Ok(());
    }
    fn writable(path: &Path) -> io::Result<()> {
        let meta = fs::symlink_metadata(path)?;
        if meta.is_dir() {
            for entry in fs::read_dir(path)? {
                writable(&entry?.path())?;
            }
        }
        let mut perm = meta.permissions();
        if perm.readonly() {
            perm.set_readonly(false);
            let _ = fs::set_permissions(path, perm);
        }
        Ok(())
    }
    let _ = writable(path);
    fs::remove_dir_all(path)
}

pub fn move_tree_file(src: &Path, dest: &Path) -> io::Result<()> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    if dest.exists() {
        let _ = fs::remove_file(dest);
    }
    if fs::rename(src, dest).is_err() {
        fs::copy(src, dest)?;
        fs::remove_file(src)?;
    }
    Ok(())
}

pub fn copy_file_to(src: &Path, dest: &Path) -> io::Result<()> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::copy(src, dest)?;
    Ok(())
}

pub fn aside_path(paths: &AppPaths, rel: &str) -> PathBuf {
    let mut dest = aside_slot(paths, &stamp_now(), rel);
    if dest.exists() {
        let file_name = dest
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "file".into());
        dest.set_file_name(format!("{file_name}-{}", stamp_now()));
    }
    dest
}

/// Đúng một chỗ trong `data\bo-qua\<stamp>\…` — dùng khi đã nhớ stamp (lần ghép dở).
pub fn aside_slot(paths: &AppPaths, stamp: &str, rel: &str) -> PathBuf {
    let mut dest = paths.aside.join(stamp);
    for part in rel_slash(rel).split('/') {
        if part.is_empty() || part == "." || part == ".." {
            continue;
        }
        dest.push(part);
    }
    dest
}

/// Mở thử để ghi hoặc xoá. Lỗi chia sẻ thì coi là đang bị chương trình khác giữ.
pub fn file_is_held(path: &Path) -> bool {
    use windows::Win32::Foundation::{
        CloseHandle, ERROR_LOCK_VIOLATION, ERROR_SHARING_VIOLATION, GENERIC_WRITE,
    };
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, DELETE, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_DELETE, FILE_SHARE_READ,
        FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    if !path.exists() {
        return false;
    }
    let wide = wide_path(path);
    let handle = unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            GENERIC_WRITE.0 | DELETE.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
    };
    match handle {
        Ok(handle) => {
            unsafe {
                let _ = CloseHandle(handle);
            }
            false
        }
        Err(err) => {
            let raw = err.code().0 as u32;
            let code = if raw & 0xFFFF_0000 == 0x8007_0000 {
                raw & 0xFFFF
            } else {
                raw
            };
            code == ERROR_SHARING_VIOLATION.0 || code == ERROR_LOCK_VIOLATION.0
        }
    }
}

/// Các đường dẫn tương đối sắp đổi mà đang bị giữ. Trống thì được ghi.
pub fn require_writable_files(project: &Path, rels: &[String]) -> Result<(), AppError> {
    let mut held = Vec::new();
    for rel in rels {
        let full = project_join(project, rel);
        if file_is_held(&full) {
            held.push(rel_slash(rel));
        }
    }
    if held.is_empty() {
        return Ok(());
    }
    Err(AppError::FileHeld(held_label(&held)))
}

fn held_label(paths: &[String]) -> String {
    const SHOW: usize = 3;
    if paths.len() <= SHOW {
        return paths.join(", ");
    }
    format!("{}, +{}", paths[..SHOW].join(", "), paths.len() - SHOW)
}

pub fn decode_source(bytes: &[u8]) -> String {
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.to_string();
    }
    decode_acp(bytes)
}

fn decode_acp(bytes: &[u8]) -> String {
    use windows::Win32::Globalization::{CP_ACP, MultiByteToWideChar};
    if bytes.is_empty() {
        return String::new();
    }
    unsafe {
        let needed = MultiByteToWideChar(CP_ACP, Default::default(), bytes, None);
        if needed <= 0 {
            return String::from_utf8_lossy(bytes).into_owned();
        }
        let mut wide = vec![0u16; needed as usize];
        let wrote = MultiByteToWideChar(CP_ACP, Default::default(), bytes, Some(&mut wide));
        if wrote <= 0 {
            return String::from_utf8_lossy(bytes).into_owned();
        }
        String::from_utf16_lossy(&wide[..wrote as usize])
    }
}

pub fn looks_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(8192).any(|b| *b == 0)
}

/// Parsed diff lines, with the old and new line numbers from each `@@` header.
/// A new file starts at line 1 on the added side. `diff --git`, `index`, and
/// the `---` / `+++` file headers are dropped. A hunk that names a function
/// becomes one hunk line. Headers are only dropped before the first hunk, so a
/// deleted line that starts with `--` stays.
pub(crate) fn present_lines(raw: &str) -> Vec<DiffLine> {
    let mut out = Vec::new();
    let mut seen_hunk = false;
    let mut rename_from: Option<String> = None;
    let mut old_no = 1u32;
    let mut new_no = 1u32;
    let mut next_hunk = 0u32;
    let mut hunk_no: Option<u32> = None;
    for raw_line in raw.split('\n') {
        let line = raw_line.trim_end_matches('\r');
        if line.starts_with("diff --git ") {
            seen_hunk = false;
            rename_from = None;
            old_no = 1;
            new_no = 1;
            hunk_no = None;
            continue;
        }
        if !seen_hunk {
            if let Some(path) = line.strip_prefix("rename from ") {
                rename_from = Some(path.to_string());
                continue;
            }
            if let Some(path) = line.strip_prefix("rename to ") {
                if let Some(from) = rename_from.take() {
                    push_hunk(&mut out, &format!("{from} \u{2192} {path}"), None);
                }
                continue;
            }
            if line.starts_with("@@") {
                let (old_start, new_start, context) = parse_hunk_header(line);
                old_no = old_start;
                new_no = new_start;
                hunk_no = Some(next_hunk);
                push_hunk(&mut out, context, Some(next_hunk));
                next_hunk = next_hunk.saturating_add(1);
                seen_hunk = true;
            }
            continue;
        }
        if line.starts_with("@@") {
            let (old_start, new_start, context) = parse_hunk_header(line);
            old_no = old_start;
            new_no = new_start;
            hunk_no = Some(next_hunk);
            push_hunk(&mut out, context, Some(next_hunk));
            next_hunk = next_hunk.saturating_add(1);
            continue;
        }
        if line == "\\ No newline at end of file" {
            continue;
        }
        if line.is_empty() {
            out.push(gap_line());
            continue;
        }
        let (kind, text) = match line.chars().next() {
            Some('+') => (DiffKind::Add, &line[1..]),
            Some('-') => (DiffKind::Del, &line[1..]),
            Some(' ') => (DiffKind::Ctx, &line[1..]),
            _ => (DiffKind::Ctx, line),
        };
        let (old, new) = match kind {
            DiffKind::Add => (None, next_no(&mut new_no)),
            DiffKind::Del => (next_no(&mut old_no), None),
            _ => (next_no(&mut old_no), next_no(&mut new_no)),
        };
        out.push(DiffLine {
            kind,
            text: text.to_string(),
            old_no: old,
            new_no: new,
            hunk: hunk_no,
        });
    }
    out
}

pub(crate) fn finish_diff(lines: Vec<DiffLine>) -> (String, Vec<DiffLine>, usize) {
    let mut lines = trim_gaps(lines);
    let hidden = lines.len().saturating_sub(crate::model::DIFF_LINE_CAP);
    if lines.len() > crate::model::DIFF_LINE_CAP {
        lines.truncate(crate::model::DIFF_LINE_CAP);
        lines = trim_gaps(lines);
    }
    let text = render_presented(&lines);
    (text, lines, hidden)
}

fn trim_gaps(mut lines: Vec<DiffLine>) -> Vec<DiffLine> {
    while lines.last().is_some_and(|line| line.kind == DiffKind::Gap) {
        lines.pop();
    }
    lines
}

fn render_presented(lines: &[DiffLine]) -> String {
    if lines.is_empty() {
        return String::new();
    }
    let mut text = String::new();
    for (index, line) in lines.iter().enumerate() {
        if index > 0 {
            text.push('\n');
        }
        match line.kind {
            DiffKind::Gap => {}
            DiffKind::Hunk => {
                text.push('\u{2026}');
                text.push(' ');
                text.push_str(&line.text);
            }
            DiffKind::Add => {
                text.push('+');
                text.push_str(&line.text);
            }
            DiffKind::Del => {
                text.push('-');
                text.push_str(&line.text);
            }
            DiffKind::Ctx => {
                text.push(' ');
                text.push_str(&line.text);
            }
        }
    }
    text.push('\n');
    text
}

fn push_hunk(out: &mut Vec<DiffLine>, context: &str, index: Option<u32>) {
    if context.is_empty() && index.is_none() {
        if !out.is_empty() {
            out.push(gap_line());
        }
        return;
    }
    if !out.is_empty() && !matches!(out.last().map(|line| line.kind), Some(DiffKind::Gap)) {
        out.push(gap_line());
    }
    out.push(DiffLine {
        kind: DiffKind::Hunk,
        text: context.to_string(),
        old_no: None,
        new_no: None,
        hunk: index,
    });
}

fn gap_line() -> DiffLine {
    DiffLine {
        kind: DiffKind::Gap,
        text: String::new(),
        old_no: None,
        new_no: None,
        hunk: None,
    }
}

#[derive(Clone, Debug)]
pub(crate) struct PatchHunk {
    pub new_start: u32,
    pub lines: Vec<(char, String)>,
}

/// Các hunk của một unified diff, đúng thứ tự `@@`.
pub(crate) fn diff_hunks(raw: &str) -> Vec<PatchHunk> {
    let mut hunks = Vec::new();
    let mut current: Option<PatchHunk> = None;
    for raw_line in raw.split('\n') {
        let line = raw_line.trim_end_matches('\r');
        if line.starts_with("diff --git ") {
            if let Some(hunk) = current.take() {
                hunks.push(hunk);
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("@@") {
            if let Some(hunk) = current.take() {
                hunks.push(hunk);
            }
            current = Some(PatchHunk {
                new_start: new_start_of(rest),
                lines: Vec::new(),
            });
            continue;
        }
        let Some(hunk) = current.as_mut() else {
            continue;
        };
        if line == "\\ No newline at end of file" || line.is_empty() {
            continue;
        }
        let Some(kind) = line.chars().next() else {
            continue;
        };
        if matches!(kind, ' ' | '+' | '-') {
            hunk.lines.push((kind, line[1..].to_string()));
        }
    }
    if let Some(hunk) = current {
        hunks.push(hunk);
    }
    hunks
}

fn new_start_of(header: &str) -> u32 {
    let Some(plus) = header.find('+') else {
        return 0;
    };
    let rest = header[plus + 1..].trim_start();
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    rest[..end].parse().unwrap_or(0)
}

/// Đảo một hunk trên nội dung file đang có. Giữ kiểu xuống dòng của file đó.
pub(crate) fn reverse_hunk(text: &str, hunk: &PatchHunk) -> Result<String, ()> {
    let crlf = text.contains("\r\n");
    let trailing = text.ends_with('\n');
    let file = split_source(text);
    let new_side: Vec<String> = hunk
        .lines
        .iter()
        .filter(|(kind, _)| *kind != '-')
        .map(|(_, body)| body.clone())
        .collect();
    let old_side: Vec<String> = hunk
        .lines
        .iter()
        .filter(|(kind, _)| *kind != '+')
        .map(|(_, body)| body.clone())
        .collect();
    let at = if new_side.is_empty() {
        hunk.new_start as usize
    } else {
        hunk.new_start.saturating_sub(1) as usize
    };
    let end = at.checked_add(new_side.len()).ok_or(())?;
    if end > file.len() || file[at..end] != new_side[..] {
        return Err(());
    }
    let mut out = Vec::with_capacity(file.len() - new_side.len() + old_side.len());
    out.extend_from_slice(&file[..at]);
    out.extend(old_side);
    out.extend_from_slice(&file[end..]);
    Ok(join_source(&out, crlf, trailing || text.is_empty()))
}

fn split_source(text: &str) -> Vec<String> {
    if text.is_empty() {
        return Vec::new();
    }
    let mut lines: Vec<String> = text
        .split('\n')
        .map(|line| line.trim_end_matches('\r').to_string())
        .collect();
    if text.ends_with('\n') {
        lines.pop();
    }
    lines
}

fn join_source(lines: &[String], crlf: bool, trailing: bool) -> String {
    if lines.is_empty() {
        return String::new();
    }
    let sep = if crlf { "\r\n" } else { "\n" };
    let mut out = lines.join(sep);
    if trailing {
        out.push_str(sep);
    }
    out
}

fn next_no(n: &mut u32) -> Option<u32> {
    if *n == 0 {
        return None;
    }
    let cur = *n;
    *n = n.saturating_add(1);
    Some(cur)
}

fn parse_hunk_header(line: &str) -> (u32, u32, &str) {
    let context = hunk_context(line);
    let mut old_start = 1u32;
    let mut new_start = 1u32;
    if let Some(rest) = line.strip_prefix("@@") {
        let rest = rest.trim_start();
        if let Some(rest) = rest.strip_prefix('-') {
            if let Some((num, rest)) = split_hunk_num(rest) {
                old_start = num;
                let rest = rest.trim_start();
                if let Some(rest) = rest.strip_prefix('+') {
                    if let Some((num, _)) = split_hunk_num(rest) {
                        new_start = num;
                    }
                }
            }
        }
    }
    (old_start, new_start, context)
}

fn split_hunk_num(s: &str) -> Option<(u32, &str)> {
    let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    if end == 0 {
        return None;
    }
    let num = s[..end].parse().ok()?;
    let rest = &s[end..];
    let rest = if let Some(rest) = rest.strip_prefix(',') {
        let end = rest
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len());
        &rest[end..]
    } else {
        rest
    };
    Some((num, rest))
}

fn hunk_context(line: &str) -> &str {
    let Some(rest) = line.strip_prefix("@@") else {
        return "";
    };
    let Some((_, tail)) = rest.split_once("@@") else {
        return "";
    };
    tail.trim()
}

pub fn form_group_key(path: &str) -> Option<String> {
    let slash = rel_slash(path);
    let (dir, name) = match slash.rfind('/') {
        Some(i) => (&slash[..i], &slash[i + 1..]),
        None => ("", slash.as_str()),
    };
    let lower = name.to_ascii_lowercase();
    let stem = if let Some(stem) = lower.strip_suffix(".designer.cs") {
        stem
    } else if let Some(stem) = lower.strip_suffix(".cs") {
        stem
    } else if let Some(stem) = lower.strip_suffix(".resx") {
        stem
    } else {
        return None;
    };
    if stem.is_empty() {
        return None;
    }
    Some(if dir.is_empty() {
        stem.to_string()
    } else {
        format!("{dir}/{stem}")
    })
}

pub fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    fn rotr(x: u32, n: u32) -> u32 {
        x.rotate_right(n)
    }
    let mut h = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).saturating_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(chunk[i * 4..i * 4 + 4].try_into().unwrap());
        }
        for i in 16..64 {
            let s0 = rotr(w[i - 15], 7) ^ rotr(w[i - 15], 18) ^ (w[i - 15] >> 3);
            let s1 = rotr(w[i - 2], 17) ^ rotr(w[i - 2], 19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = rotr(e, 6) ^ rotr(e, 11) ^ rotr(e, 25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = rotr(a, 2) ^ rotr(a, 13) ^ rotr(a, 22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for (i, value) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&value.to_be_bytes());
    }
    out
}

pub fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0xf) as usize] as char);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::DiffKind;

    #[test]
    fn sha256_known_vectors() {
        assert_eq!(
            hex_encode(&sha256(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hex_encode(&sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn tidy_share_path_keeps_unc_and_drops_verbatim_prefix() {
        assert_eq!(tidy_share_path(r"\\MAY\dev\app.git"), r"\\MAY\dev\app.git");
        assert_eq!(tidy_share_path(r"\\MAY\dev\app.git\"), r"\\MAY\dev\app.git");
        assert_eq!(tidy_share_path("//MAY/dev/app.git/"), r"\\MAY\dev\app.git");
        assert_eq!(
            tidy_share_path(r"\\?\UNC\MAY\dev\app.git"),
            r"\\MAY\dev\app.git"
        );
        assert_eq!(tidy_share_path(r"\\?\D:\work"), r"D:\work");
        assert_eq!(tidy_share_path(r"D:\"), r"D:\");
    }

    #[test]
    fn share_folder_drops_git_file_and_keeps_bare_repo_name() {
        assert_eq!(share_folder(r"\\MAY\share\app"), r"\\MAY\share\app");
        assert_eq!(share_folder(r"\\MAY\share\app.git"), r"\\MAY\share\app.git");
        assert_eq!(share_folder(r"\\MAY\share\app\.git"), r"\\MAY\share\app");
        assert_eq!(share_folder(r"\\MAY\share\app\.GIT\"), r"\\MAY\share\app");
        assert_eq!(share_folder("//MAY/share/app/.git"), r"\\MAY\share\app");
    }

    #[test]
    fn unc_and_share_id_are_stable() {
        assert_eq!(
            to_git_url(r"\\MAY-1\dev\quan-ly.git"),
            "//MAY-1/dev/quan-ly.git"
        );
        assert_eq!(
            share_id(r"\\MAY-1\dev\quan-ly.git"),
            share_id("//MAY-1/dev/quan-ly.git/")
        );
        assert_eq!(share_host(r"\\MAY-1\dev\quan-ly.git"), "MAY-1");
        assert!(share_ref(r"\\MAY-1\dev\quan-ly.git").starts_with("refs/gitonlan/shares/"));
    }

    fn shown(raw: &str) -> String {
        finish_diff(present_lines(raw)).0
    }

    #[test]
    fn present_diff_keeps_code_and_drops_git_headers() {
        let raw = "\
diff --git a/Form/DonHang.cs b/Form/DonHang.cs
index 111..222 100644
--- a/Form/DonHang.cs
+++ b/Form/DonHang.cs
@@ -10,6 +10,7 @@ void Luu()
     public void Luu()
-        if (soLuong <= 0) return;
+        if (soLuong <= 0) {
+            return;
+        }
         Save();
\\ No newline at end of file
";
        let text = shown(raw);
        assert!(!text.contains("diff --git"));
        assert!(!text.contains("index "));
        assert!(!text.contains("--- a/"));
        assert!(!text.contains("No newline"));
        assert!(text.contains("\u{2026} void Luu()"));
        assert!(text.contains("-        if (soLuong <= 0) return;"));
        assert!(text.contains("+            return;"));
        assert!(text.contains("         Save();"));
    }

    #[test]
    fn present_diff_keeps_a_deleted_line_that_looks_like_a_header() {
        let raw = "\
--- a/Foo.cs
+++ b/Foo.cs
@@ -1 +1 @@
---- keep
--- also keep
";
        let text = shown(raw);
        assert!(text.contains("---- keep"));
        assert!(text.contains("--- also keep"));
        assert!(!text.contains("--- a/"));
    }

    #[test]
    fn present_diff_notes_a_rename_and_skips_empty_hunk_titles() {
        let raw = "\
diff --git a/Foo.cs b/Bar.cs
rename from Foo.cs
rename to Bar.cs
@@ -1,2 +1,2 @@
-a
+b
@@ -8,2 +8,2 @@
 c
";
        let text = shown(raw);
        assert!(text.starts_with("\u{2026} Foo.cs \u{2192} Bar.cs\n"));
        assert!(text.contains("-a\n"));
        assert!(text.contains("+b\n"));
        assert!(!text.contains("@@"));
    }

    #[test]
    fn present_lines_number_each_side_of_a_hunk() {
        let raw = "\
@@ -10,6 +10,7 @@ void Luu()
     public void Luu()
-        if (soLuong <= 0) return;
+        if (soLuong <= 0) {
+            return;
+        }
         Save();
";
        let lines = present_lines(raw);
        let del = lines
            .iter()
            .find(|line| line.kind == DiffKind::Del && line.text.contains("soLuong"))
            .unwrap();
        assert_eq!(del.old_no, Some(11));
        assert_eq!(del.new_no, None);
        let added = lines
            .iter()
            .find(|line| line.kind == DiffKind::Add && line.text.contains("return;"))
            .unwrap();
        assert_eq!(added.old_no, None);
        assert_eq!(added.new_no, Some(12));
        let save = lines
            .iter()
            .find(|line| line.text.contains("Save()"))
            .unwrap();
        assert_eq!(save.kind, DiffKind::Ctx);
        assert_eq!(save.old_no, Some(12));
        assert_eq!(save.new_no, Some(14));
        let hunk = lines
            .iter()
            .find(|line| line.kind == DiffKind::Hunk)
            .unwrap();
        assert_eq!(hunk.text, "void Luu()");
        assert_eq!(hunk.hunk, Some(0));
        assert_eq!(del.hunk, Some(0));
    }

    #[test]
    fn reverse_hunk_puts_one_section_back() {
        let before = "alpha\nkeep\nold\n";
        let after = "alpha\nkeep\nnew\n";
        let raw = "\
@@ -1,3 +1,3 @@
 alpha
 keep
-old
+new
";
        let hunks = diff_hunks(raw);
        assert_eq!(hunks.len(), 1);
        assert_eq!(reverse_hunk(after, &hunks[0]).unwrap(), before);
        let second = "\
@@ -1,1 +1,1 @@
-a
+b
@@ -8,1 +8,1 @@
-c
+d
";
        let both = diff_hunks(second);
        assert_eq!(both.len(), 2);
        assert_eq!(both[1].new_start, 8);
        let file = "b\n2\n3\n4\n5\n6\n7\nd\n";
        assert_eq!(
            reverse_hunk(file, &both[1]).unwrap(),
            "b\n2\n3\n4\n5\n6\n7\nc\n"
        );
    }

    #[test]
    fn a_new_file_is_numbered_from_one() {
        let raw = "\
diff --git a/A.cs b/A.cs
new file mode 100644
--- /dev/null
+++ b/A.cs
@@ -0,0 +1,2 @@
+alpha
+beta
";
        let lines = present_lines(raw);
        let adds: Vec<_> = lines
            .iter()
            .filter(|line| line.kind == DiffKind::Add)
            .collect();
        assert_eq!(adds[0].text, "alpha");
        assert_eq!(adds[0].old_no, None);
        assert_eq!(adds[0].new_no, Some(1));
        assert_eq!(adds[1].new_no, Some(2));
        assert!(shown(raw).contains("+alpha\n+beta\n"));
    }

    #[test]
    fn form_groups_designer_files() {
        assert_eq!(
            form_group_key(r"Form\DonHang.cs").as_deref(),
            Some("Form/donhang")
        );
        assert_eq!(
            form_group_key(r"Form/DonHang.Designer.cs").as_deref(),
            Some("Form/donhang")
        );
        assert_eq!(
            form_group_key(r"Form/DonHang.resx").as_deref(),
            Some("Form/donhang")
        );
        assert!(form_group_key("readme.txt").is_none());
    }
}
