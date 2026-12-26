use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::SendMessageW;
use windows::core::HSTRING;

// Only pass integers and handles here. Use send_text or send_struct for pointers.
pub(crate) fn send(hwnd: HWND, message: u32, wparam: usize, lparam: isize) -> isize {
    // SAFETY: Callers use only messages with integer or handle parameters.
    unsafe { SendMessageW(hwnd, message, Some(WPARAM(wparam)), Some(LPARAM(lparam))) }.0
}

pub(crate) fn send_text(hwnd: HWND, message: u32, text: &str) -> isize {
    let text = HSTRING::from(text);
    let lparam = LPARAM(text.as_ptr() as isize);
    // SAFETY: The control copies the NUL-terminated string during synchronous dispatch.
    unsafe { SendMessageW(hwnd, message, None, Some(lparam)) }.0
}

pub(crate) fn send_struct<T>(hwnd: HWND, message: u32, wparam: usize, value: &T) -> isize {
    let lparam = LPARAM(std::ptr::from_ref(value) as isize);
    // SAFETY: Callers pass the structure expected by the message. The control only reads it during
    // synchronous dispatch.
    unsafe { SendMessageW(hwnd, message, Some(WPARAM(wparam)), Some(lparam)) }.0
}
