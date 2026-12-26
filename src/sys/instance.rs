use std::sync::OnceLock;

use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE, LPARAM, WPARAM};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, FindWindowW, GetWindowThreadProcessId, PostMessageW,
    RegisterWindowMessageW,
};
use windows::core::{HSTRING, Owned, w};

pub(crate) fn claim(name: &str) -> Option<Owned<HANDLE>> {
    let name = HSTRING::from(format!("Local\\{name}"));
    // SAFETY: The name lives until the call returns.
    let handle = unsafe { CreateMutexW(None, false, &name) }.ok()?;
    // SAFETY: Read the thread-local error before another Win32 call can overwrite it.
    let error = unsafe { GetLastError() };
    // SAFETY: CreateMutexW returns a new handle even for an existing mutex.
    let mutex = unsafe { Owned::new(handle) };
    (error != ERROR_ALREADY_EXISTS).then_some(mutex)
}

pub(crate) fn request_message() -> u32 {
    static MESSAGE: OnceLock<u32> = OnceLock::new();
    // SAFETY: The name is static.
    *MESSAGE.get_or_init(|| unsafe { RegisterWindowMessageW(w!("lunette.request")) })
}

pub(crate) fn post_request(class: &str, code: u32) -> bool {
    // SAFETY: The class name lives until the call returns.
    let Ok(hwnd) = (unsafe { FindWindowW(&HSTRING::from(class), None) }) else {
        return false;
    };
    let mut process = 0;
    // SAFETY: process is a writable DWORD. Windows validates the HWND.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut process)) };
    // SAFETY: Windows validates the PID, including if the process has exited.
    let _ = unsafe { AllowSetForegroundWindow(process) };
    // SAFETY: The request contains an integer code and no borrowed data.
    unsafe {
        PostMessageW(
            Some(hwnd),
            request_message(),
            WPARAM(code as usize),
            LPARAM(0),
        )
    }
    .is_ok()
}
