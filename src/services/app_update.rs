use windows::Win32::Networking::WinHttp::{
    INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ADDREQ_FLAG_ADD,
    WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
    WinHttpAddRequestHeaders, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
    WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
    WinHttpSendRequest, WinHttpSetTimeouts,
};
use windows::core::PCWSTR;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const RELEASE_PAGE: &str = "https://github.com/monleak/GitOnLAN/releases/latest";

const LATEST_URL_HOST: &str = "api.github.com";
const LATEST_URL_PATH: &str = "/repos/monleak/GitOnLAN/releases/latest";

struct HttpHandle(*mut core::ffi::c_void);

impl Drop for HttpHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

pub fn newer_release() -> bool {
    fetch_tag().is_some_and(|tag| is_newer(VERSION, &tag))
}

pub fn is_newer(current: &str, tag: &str) -> bool {
    let Some(current) = version_parts(current) else {
        return false;
    };
    let Some(remote) = version_parts(tag) else {
        return false;
    };
    let len = current.len().max(remote.len());
    for index in 0..len {
        let have = current.get(index).copied().unwrap_or(0);
        let found = remote.get(index).copied().unwrap_or(0);
        if found > have {
            return true;
        }
        if found < have {
            return false;
        }
    }
    false
}

fn version_parts(text: &str) -> Option<Vec<u64>> {
    let text = text.trim();
    let text = text
        .strip_prefix('v')
        .or_else(|| text.strip_prefix('V'))
        .unwrap_or(text);
    let text = text.split(['-', '+']).next().unwrap_or(text);
    if text.is_empty() {
        return None;
    }
    let mut parts = Vec::new();
    for piece in text.split('.') {
        if piece.is_empty() {
            return None;
        }
        parts.push(piece.parse().ok()?);
    }
    if parts.is_empty() { None } else { Some(parts) }
}

fn tag_from_release_json(body: &str) -> Option<String> {
    #[derive(serde::Deserialize)]
    struct LatestRelease {
        tag_name: String,
    }
    let release: LatestRelease = serde_json::from_str(body).ok()?;
    let tag = release.tag_name.trim();
    if tag.is_empty() {
        None
    } else {
        Some(tag.to_string())
    }
}

fn fetch_tag() -> Option<String> {
    let agent = crate::util::wide("GitOnLAN");
    let session = unsafe {
        WinHttpOpen(
            PCWSTR(agent.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        )
    };
    if session.is_null() {
        return None;
    }
    let session = HttpHandle(session);
    if unsafe { WinHttpSetTimeouts(session.0, 4000, 4000, 8000, 8000) }.is_err() {
        return None;
    }
    let host = crate::util::wide(LATEST_URL_HOST);
    let connect = unsafe {
        WinHttpConnect(
            session.0,
            PCWSTR(host.as_ptr()),
            INTERNET_DEFAULT_HTTPS_PORT,
            0,
        )
    };
    if connect.is_null() {
        return None;
    }
    let connect = HttpHandle(connect);
    let verb = crate::util::wide("GET");
    let path = crate::util::wide(LATEST_URL_PATH);
    let request = unsafe {
        WinHttpOpenRequest(
            connect.0,
            PCWSTR(verb.as_ptr()),
            PCWSTR(path.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        )
    };
    if request.is_null() {
        return None;
    }
    let request = HttpHandle(request);
    let headers = "Accept: application/vnd.github+json\r\nUser-Agent: GitOnLAN\r\nX-GitHub-Api-Version: 2022-11-28\r\n"
        .encode_utf16()
        .collect::<Vec<_>>();
    if unsafe { WinHttpAddRequestHeaders(request.0, &headers, WINHTTP_ADDREQ_FLAG_ADD) }.is_err() {
        return None;
    }
    if unsafe { WinHttpSendRequest(request.0, None, None, 0, 0, 0) }.is_err() {
        return None;
    }
    if unsafe { WinHttpReceiveResponse(request.0, std::ptr::null_mut()) }.is_err() {
        return None;
    }
    let mut status = 0u32;
    let mut size = 4u32;
    let mut index = 0u32;
    if unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status as *mut u32 as *mut _),
            &mut size,
            &mut index,
        )
    }
    .is_err()
        || status != 200
    {
        return None;
    }
    let mut body = Vec::new();
    loop {
        let mut available = 0u32;
        if unsafe { WinHttpQueryDataAvailable(request.0, &mut available) }.is_err() {
            return None;
        }
        if available == 0 {
            break;
        }
        let take = available.min(64 * 1024);
        if body.len() + take as usize > 1024 * 1024 {
            return None;
        }
        let mut buf = vec![0u8; take as usize];
        let mut read = 0u32;
        if unsafe { WinHttpReadData(request.0, buf.as_mut_ptr() as *mut _, take, &mut read) }
            .is_err()
        {
            return None;
        }
        if read == 0 {
            break;
        }
        body.extend_from_slice(&buf[..read as usize]);
    }
    let text = String::from_utf8(body).ok()?;
    tag_from_release_json(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newer_tag_is_higher() {
        assert!(is_newer("0.1.0", "v0.2.0"));
        assert!(is_newer("0.1.0", "0.1.1"));
        assert!(is_newer("0.1.0", "v0.1.0.1"));
        assert!(!is_newer("0.1.0", "v0.1.0"));
        assert!(!is_newer("0.1.0", "0.1"));
        assert!(!is_newer("0.1.0", "v0.0.9"));
        assert!(!is_newer("0.1.0", "nightly"));
        assert!(!is_newer("0.1.0", ""));
    }

    #[test]
    fn release_json_reads_tag_only() {
        let body = r#"{"tag_name":"v0.3.0","html_url":"https://example.invalid","draft":false}"#;
        assert_eq!(tag_from_release_json(body).as_deref(), Some("v0.3.0"));
        assert!(tag_from_release_json("{}").is_none());
        assert!(tag_from_release_json("not json").is_none());
        assert!(tag_from_release_json(r#"{"tag_name":"  "}"#).is_none());
    }
}
