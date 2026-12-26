use std::sync::OnceLock;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION,
    NOTIFYICON_VERSION_4, NOTIFYICONDATAW, NOTIFYICONDATAW_0, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{HICON, RegisterWindowMessageW, WM_APP};
use windows::core::w;

pub(crate) const CALLBACK: u32 = WM_APP + 1;

// NOTIFYICONDATAW is packed on 32-bit Windows. Avoid references to unaligned fields.
fn data(hwnd: HWND, tip: &str, icon: Option<HICON>) -> NOTIFYICONDATAW {
    let mut text = [0u16; 128];
    let max_len = text.len() - 1;
    for (slot, unit) in text.iter_mut().zip(tip.encode_utf16().take(max_len)) {
        *slot = unit;
    }
    let mut flags = NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
    if icon.is_some() {
        flags |= NIF_ICON;
    }
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        // A GUID would bind the icon to the executable path and break it if the file moves.
        uID: 1,
        uFlags: flags,
        uCallbackMessage: CALLBACK,
        hIcon: icon.unwrap_or_default(),
        szTip: text,
        Anonymous: NOTIFYICONDATAW_0 {
            uVersion: NOTIFYICON_VERSION_4,
        },
        ..Default::default()
    }
}

pub(crate) fn add(hwnd: HWND, tip: &str, icon: Option<HICON>) {
    let data = data(hwnd, tip, icon);
    // SAFETY: cbSize matches NOTIFYICONDATAW and the tooltip is stored inline.
    if !unsafe { Shell_NotifyIconW(NIM_ADD, &raw const data) }.as_bool() {
        // SAFETY: cbSize matches NOTIFYICONDATAW and the tooltip is stored inline.
        let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &raw const data) };
    }
    // SAFETY: cbSize matches NOTIFYICONDATAW and the tooltip is stored inline.
    let _ = unsafe { Shell_NotifyIconW(NIM_SETVERSION, &raw const data) };
}

pub(crate) fn remove(hwnd: HWND) {
    let data = data(hwnd, "", None);
    // SAFETY: cbSize matches NOTIFYICONDATAW and the tooltip is stored inline.
    let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &raw const data) };
}

pub(crate) fn taskbar_created() -> u32 {
    static MESSAGE: OnceLock<u32> = OnceLock::new();
    // SAFETY: The name is static.
    *MESSAGE.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}
