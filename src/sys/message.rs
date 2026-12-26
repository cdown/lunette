use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GA_ROOT, GetAncestor, GetMessageW, GetQueueStatus, IsDialogMessageW, MSG,
    PM_REMOVE, PeekMessageW, PostQuitMessage, QS_ALLINPUT, TranslateMessage, WM_QUIT,
};

use crate::error::Result;
use crate::state;
use crate::window::PumpResult;

pub(crate) fn pump(wait: bool) -> Result<PumpResult> {
    let mut message = MSG::default();
    if wait {
        // SAFETY: message is writable MSG storage.
        let result = unsafe { GetMessageW(&raw mut message, None, 0, 0) };
        if result.0 == -1 {
            return Err(windows::core::Error::from_thread().into());
        }
    } else {
        // SAFETY: message is writable MSG storage.
        if !unsafe { PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            return Ok(PumpResult::Idle);
        }
    }
    if message.message == WM_QUIT {
        // An outer message loop still needs to see WM_QUIT.
        post_quit(message.wParam.0 as i32);
        return Ok(PumpResult::Quit);
    }
    // SAFETY: Windows checks the window handle.
    let root = unsafe { GetAncestor(message.hwnd, GA_ROOT) };
    if root != HWND::default() && state::lookup(root).is_some() {
        // SAFETY: root is a registered window and message came from this thread's queue.
        if unsafe { IsDialogMessageW(root, &raw const message) }.as_bool() {
            return Ok(PumpResult::Dispatched);
        }
    }
    // SAFETY: message was retrieved from the current thread queue.
    let _ = unsafe { TranslateMessage(&raw const message) };
    // SAFETY: message was retrieved from the current thread queue.
    unsafe { DispatchMessageW(&raw const message) };
    Ok(PumpResult::Dispatched)
}

pub(crate) fn is_queue_empty() -> bool {
    // SAFETY: QS_ALLINPUT is a valid queue status mask.
    let status = unsafe { GetQueueStatus(QS_ALLINPUT) };
    // Only the high word describes the current queue contents.
    status >> 16 == 0
}

fn post_quit(code: i32) {
    // SAFETY: PostQuitMessage copies the exit code into the current thread queue.
    unsafe { PostQuitMessage(code) };
}
