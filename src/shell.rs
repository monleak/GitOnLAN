use std::path::PathBuf;

use windows::Win32::Foundation::{ERROR_SUCCESS, NO_ERROR};
use windows::Win32::NetworkManagement::WNet::{
    UNIVERSAL_NAME_INFO_LEVEL, UNIVERSAL_NAME_INFOW, WNetGetUniversalNameW,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW,
};
use windows::Win32::UI::Shell::{
    FOLDERID_NetworkFolder, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_PATHMUSTEXIST,
    FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, IShellItem, KF_FLAG_DEFAULT,
    SHCreateItemFromParsingName, SHGetKnownFolderItem, SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONWARNING, MB_OK, MessageBoxW};
use windows::core::{GUID, PCWSTR};

use crate::util;

pub fn error_box(text: &str) {
    let body = util::wide(text);
    let title = util::wide("GitOnLAN");
    unsafe {
        let _ = MessageBoxW(
            None,
            PCWSTR(body.as_ptr()),
            PCWSTR(title.as_ptr()),
            MB_OK | MB_ICONWARNING,
        );
    }
}

pub fn webview2_installed() -> bool {
    const KEY: &str =
        r"SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    const KEY_32: &str =
        r"SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER]
        .into_iter()
        .any(|root| reg_pv(root, KEY) || reg_pv(root, KEY_32))
}

fn reg_pv(root: windows::Win32::System::Registry::HKEY, subkey: &str) -> bool {
    let key = util::wide(subkey);
    let name = util::wide("pv");
    let mut buf = [0u16; 64];
    let mut size = (buf.len() * 2) as u32;
    let status = unsafe {
        RegGetValueW(
            root,
            PCWSTR(key.as_ptr()),
            PCWSTR(name.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut _),
            Some(&mut size),
        )
    };
    if status != ERROR_SUCCESS || size < 4 {
        return false;
    }
    let chars = (size as usize / 2).saturating_sub(1);
    let text = String::from_utf16_lossy(&buf[..chars.min(buf.len())]);
    let text = text.trim().trim_end_matches('\0');
    !text.is_empty() && text != "0.0.0.0"
}

const SHARE_DIALOG: GUID = GUID::from_u128(0x4e8c1a73_b2d6_4f90_8c15_6a0d3e7b9f24);
const PROJECT_FILE_DIALOG: GUID = GUID::from_u128(0x7c2a9e14_5b80_4d33_9f61_2c8e0a6d4b17);
const PROJECT_FOLDER_DIALOG: GUID = GUID::from_u128(0x91d4e0ab_3c57_4a18_b6e2_8f05c1d79a36);

pub fn pick_folder() -> Option<PathBuf> {
    show_folder_dialog(None, "")
}

pub fn pick_share(title: &str) -> Option<PathBuf> {
    show_folder_dialog(Some(SHARE_DIALOG), title).map(as_share_path)
}

pub fn pick_project_path(start: &std::path::Path, folder: bool, title: &str) -> Option<PathBuf> {
    let guid = if folder {
        PROJECT_FOLDER_DIALOG
    } else {
        PROJECT_FILE_DIALOG
    };
    show_pick(Some(guid), title, folder, Some(start))
}

fn show_folder_dialog(client: Option<GUID>, title: &str) -> Option<PathBuf> {
    show_pick(client, title, true, None)
}

fn show_pick(
    client: Option<GUID>,
    title: &str,
    folder: bool,
    start: Option<&std::path::Path>,
) -> Option<PathBuf> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let mut options = FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST;
        options |= if folder {
            FOS_PICKFOLDERS
        } else {
            FOS_FILEMUSTEXIST
        };
        dialog.SetOptions(options).ok()?;
        if let Some(guid) = client {
            let _ = dialog.SetClientGuid(&guid);
            if start.is_none() {
                if let Ok(network) = SHGetKnownFolderItem::<IShellItem>(
                    &FOLDERID_NetworkFolder,
                    KF_FLAG_DEFAULT,
                    None,
                ) {
                    let _ = dialog.SetDefaultFolder(&network);
                }
            }
        }
        if let Some(start) = start {
            if let Some(item) = folder_item(start) {
                let _ = dialog.SetFolder(&item);
                let _ = dialog.SetDefaultFolder(&item);
            }
        }
        if !title.is_empty() {
            let wide = util::wide(title);
            let _ = dialog.SetTitle(PCWSTR(wide.as_ptr()));
        }
        dialog.Show(None).ok()?;
        let item = dialog.GetResult().ok()?;
        let name = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let text = read_pwstr(name);
        CoTaskMemFree(Some(name.0 as *const _));
        if text.is_empty() {
            None
        } else {
            Some(PathBuf::from(text))
        }
    }
}

fn folder_item(path: &std::path::Path) -> Option<IShellItem> {
    let text = path.to_string_lossy();
    let wide = util::wide(&text);
    unsafe { SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None).ok() }
}

fn as_share_path(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy();
    let resolved = if !util::is_unc(&text) && text.as_bytes().get(1) == Some(&b':') {
        universal_name(&text).unwrap_or_else(|| text.into_owned())
    } else {
        text.into_owned()
    };
    PathBuf::from(util::share_folder(&resolved))
}

fn universal_name(path: &str) -> Option<String> {
    #[repr(C, align(8))]
    struct NameBuf {
        bytes: [u8; 4096],
    }
    let wide = util::wide(path);
    let mut buf = NameBuf { bytes: [0; 4096] };
    let mut size = buf.bytes.len() as u32;
    let status = unsafe {
        WNetGetUniversalNameW(
            PCWSTR(wide.as_ptr()),
            UNIVERSAL_NAME_INFO_LEVEL,
            buf.bytes.as_mut_ptr() as *mut _,
            &mut size,
        )
    };
    if status != NO_ERROR {
        return None;
    }
    let info = unsafe { &*(buf.bytes.as_ptr() as *const UNIVERSAL_NAME_INFOW) };
    let text = unsafe { info.lpUniversalName.to_string().ok()? };
    if util::is_unc(&text) {
        Some(text)
    } else {
        None
    }
}

fn read_pwstr(ptr: windows::core::PWSTR) -> String {
    if ptr.is_null() {
        return String::new();
    }
    unsafe { ptr.to_string().unwrap_or_default() }
}
