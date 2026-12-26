use std::rc::Rc;
use std::sync::{Mutex, PoisonError};

use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CAPTION_BUTTON_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    COLOR_BTNFACE, GetMonitorInfoW, HBRUSH, MONITOR_DEFAULTTONEAREST, MONITORINFO,
    MonitorFromWindow, RDW_ALLCHILDREN, RDW_UPDATENOW, RedrawWindow,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, GetDpiForWindow, GetSystemMetricsForDpi,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CW_USEDEFAULT, ChangeWindowMessageFilterEx, CreateWindowExW, DestroyWindow, GetCursorPos,
    GetWindowRect, GetWindowTextLengthW, GetWindowTextW, IDC_ARROW, IsIconic, IsWindowVisible,
    LoadCursorW, MSGFLT_ALLOW, PostMessageW, RegisterClassExW, SM_CXSIZE, SM_CXSMICON, SW_HIDE,
    SW_RESTORE, SW_SHOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SYSTEM_METRICS_INDEX, SetForegroundWindow, SetWindowPos, ShowWindow, UIS_INITIALIZE,
    WINDOW_EX_STYLE, WINDOW_STYLE, WM_CHANGEUISTATE, WM_NULL, WNDCLASSEXW, WS_CAPTION,
    WS_EX_CONTROLPARENT, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU,
};
use windows::core::{HSTRING, PCWSTR};

use crate::error::Result;
use crate::state::{self, WindowState};
use crate::sys::font::Font;
use crate::sys::procedure::window_proc;
use crate::sys::send::send;

const STYLE: WINDOW_STYLE =
    WINDOW_STYLE(WS_OVERLAPPED.0 | WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0);
const EX_STYLE: WINDOW_EX_STYLE = WS_EX_CONTROLPARENT;

// Only reuse classes registered here. A name collision could route messages to a different window
// procedure.
pub(crate) fn register_class(name: &str) -> Result<()> {
    static REGISTERED: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let mut registered = REGISTERED.lock().unwrap_or_else(PoisonError::into_inner);
    if registered.iter().any(|known| known == name) {
        return Ok(());
    }
    // SAFETY: NULL requests the current executable without incrementing its reference count.
    let instance = unsafe { GetModuleHandleW(None) }?.into();
    // SAFETY: IDC_ARROW is a predefined cursor resource ID.
    let cursor = unsafe { LoadCursorW(None, IDC_ARROW) }?;
    let class_name = HSTRING::from(name);
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(window_proc),
        hInstance: instance,
        hCursor: cursor,
        // System colour brushes use the colour index plus one.
        hbrBackground: HBRUSH((COLOR_BTNFACE.0 + 1) as usize as *mut _),
        lpszClassName: PCWSTR(class_name.as_ptr()),
        ..Default::default()
    };
    // SAFETY: cbSize matches WNDCLASSEXW. The class name lives through registration and window_proc
    // has static lifetime.
    if unsafe { RegisterClassExW(&raw const class) } == 0 {
        return Err(windows::core::Error::from_thread().into());
    }
    registered.push(name.to_owned());
    Ok(())
}

pub(crate) fn create(
    state: &Rc<WindowState>,
    class: &str,
    title: &str,
    minimise_button: bool,
) -> Result<HWND> {
    let style = if minimise_button {
        STYLE
    } else {
        WINDOW_STYLE(STYLE.0 & !WS_MINIMIZEBOX.0)
    };
    // SAFETY: NULL requests the current executable without incrementing its reference count.
    let instance = unsafe { GetModuleHandleW(None) }?;
    let _pending = state::register_pending(state);
    // SAFETY: Both strings are NUL-terminated and live through creation. window_proc accepts a null
    // creation parameter.
    let hwnd = unsafe {
        CreateWindowExW(
            EX_STYLE,
            &HSTRING::from(class),
            &HSTRING::from(title),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            None,
            None,
            Some(instance.into()),
            None,
        )
    }?;
    Ok(hwnd)
}

pub(crate) fn text(hwnd: HWND) -> String {
    String::from_utf16_lossy(&text_units(hwnd))
}

pub(crate) fn text_units(hwnd: HWND) -> Vec<u16> {
    // SAFETY: Windows checks the window handle.
    let length = unsafe { GetWindowTextLengthW(hwnd) };
    let mut text = vec![0u16; usize::try_from(length).unwrap_or(0) + 1];
    // SAFETY: The mutable slice supplies the buffer capacity in UTF-16 units.
    let copied = unsafe { GetWindowTextW(hwnd, &mut text) };
    text.truncate(usize::try_from(copied).unwrap_or(0));
    text
}

pub(crate) fn dpi(hwnd: HWND) -> u32 {
    // SAFETY: Windows checks the window handle.
    match unsafe { GetDpiForWindow(hwnd) } {
        0 => 96,
        dpi => dpi,
    }
}

pub(crate) fn title_width(hwnd: HWND, dpi: u32) -> i32 {
    let title = text(hwnd);
    let font = Font::caption(dpi);
    let icon = metric(SM_CXSMICON, dpi);
    // Window titles have no mnemonics.
    let text = font.measure_text(&title.replace('&', "&&")).width;
    // Padding on either side of the icon and before the caption buttons.
    font.px(8) + icon + font.px(8) + text + font.px(8) + caption_buttons_width(hwnd, dpi)
}

// SM_CXSIZE underestimates the button width on Windows 11. Prefer the DWM bounds.
fn caption_buttons_width(hwnd: HWND, dpi: u32) -> i32 {
    let mut bounds = RECT::default();
    // SAFETY: The attribute writes a RECT and the supplied size matches bounds.
    let result = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_BUTTON_BOUNDS,
            (&raw mut bounds).cast(),
            size_of::<RECT>() as u32,
        )
    };
    if result.is_ok() && bounds.right > bounds.left {
        return bounds.right - bounds.left;
    }
    3 * metric(SM_CXSIZE, dpi)
}

pub(crate) fn metric(metric_id: SYSTEM_METRICS_INDEX, dpi: u32) -> i32 {
    // SAFETY: The metric index and DPI are passed by value.
    unsafe { GetSystemMetricsForDpi(metric_id, dpi) }
}

pub(crate) fn resize_client(hwnd: HWND, width: i32, height: i32, dpi: u32) {
    let mut frame = RECT {
        left: 0,
        top: 0,
        right: width,
        bottom: height,
    };
    // SAFETY: frame is an initialised, writable RECT.
    let _ = unsafe { AdjustWindowRectExForDpi(&raw mut frame, STYLE, false, EX_STYLE, dpi) };
    // SAFETY: Windows checks the window handle.
    let _ = unsafe {
        SetWindowPos(
            hwnd,
            None,
            0,
            0,
            frame.right - frame.left,
            frame.bottom - frame.top,
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        )
    };
}

pub(crate) fn screen_rect(hwnd: HWND) -> RECT {
    let mut rect = RECT::default();
    // SAFETY: rect is writable RECT storage. Windows validates the HWND.
    let _ = unsafe { GetWindowRect(hwnd, &raw mut rect) };
    rect
}

// WM_DPICHANGED supplies an untrusted RECT pointer. Calculate the new position locally, preserving
// the drag point under the cursor.
pub(crate) fn reposition(hwnd: HWND, old_rect: RECT, dragging: bool) {
    let rect = screen_rect(hwnd);
    let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
    let (old_width, old_height) = (
        old_rect.right - old_rect.left,
        old_rect.bottom - old_rect.top,
    );
    let mut cursor = POINT::default();
    let (mut left, mut top) = (old_rect.left, old_rect.top);
    if dragging
        && old_width > 0
        && old_height > 0
        // SAFETY: cursor is writable POINT storage.
        && unsafe { GetCursorPos(&raw mut cursor) }.is_ok()
    {
        left = cursor.x - (cursor.x - old_rect.left) * width / old_width;
        top = cursor.y - (cursor.y - old_rect.top) * height / old_height;
    }
    if let Some(work) = work_area(hwnd) {
        left = left.min(work.right - width).max(work.left);
        top = top.min(work.bottom - height).max(work.top);
    }
    move_to(hwnd, left, top);
}

pub(crate) fn centre(hwnd: HWND) {
    let Some(work) = work_area(hwnd) else {
        return;
    };
    let rect = screen_rect(hwnd);
    let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
    let left = work.left + (work.right - work.left - width) / 2;
    let top = work.top + (work.bottom - work.top - height) / 2;
    move_to(hwnd, left.max(work.left), top.max(work.top));
}

pub(crate) fn work_area(hwnd: HWND) -> Option<RECT> {
    // SAFETY: Windows checks the window handle.
    let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: cbSize matches MONITORINFO and Windows validates the monitor handle.
    unsafe { GetMonitorInfoW(monitor, &raw mut info) }
        .as_bool()
        .then_some(info.rcWork)
}

fn move_to(hwnd: HWND, left: i32, top: i32) {
    // SAFETY: Windows checks the window handle.
    let _ = unsafe {
        SetWindowPos(
            hwnd,
            None,
            left,
            top,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        )
    };
}

pub(crate) fn repaint_now(hwnd: HWND) {
    // SAFETY: Windows checks the window handle.
    let _ = unsafe { RedrawWindow(Some(hwnd), None, None, RDW_UPDATENOW | RDW_ALLCHILDREN) };
}

pub(crate) fn hide(hwnd: HWND) {
    // SAFETY: Windows checks the window handle.
    let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
}

pub(crate) fn is_visible(hwnd: HWND) -> bool {
    // SAFETY: Windows checks the window handle.
    unsafe { IsWindowVisible(hwnd) }.as_bool()
}

pub(crate) fn is_minimised(hwnd: HWND) -> bool {
    // SAFETY: Windows checks the window handle.
    unsafe { IsIconic(hwnd) }.as_bool()
}

pub(crate) fn show_and_activate(hwnd: HWND) {
    let command = if is_minimised(hwnd) {
        SW_RESTORE
    } else {
        SW_SHOW
    };
    // SAFETY: Windows checks the window handle.
    let _ = unsafe { ShowWindow(hwnd, command) };
    // SAFETY: Windows checks the window handle.
    let _ = unsafe { SetForegroundWindow(hwnd) };
}

pub(crate) fn show(hwnd: HWND) {
    // SAFETY: Windows checks the window handle.
    let _ = unsafe { ShowWindow(hwnd, SW_SHOW) };
    // Only dialogs initialise focus and mnemonic visibility automatically.
    send(hwnd, WM_CHANGEUISTATE, UIS_INITIALIZE as usize, 0);
}

pub(crate) fn destroy(hwnd: HWND) {
    // SAFETY: Windows checks the window handle.
    let _ = unsafe { DestroyWindow(hwnd) };
}

// Allow messages from lower-integrity processes, eg. Explorer when running elevated.
pub(crate) fn allow_message(hwnd: HWND, message: u32) {
    // SAFETY: Windows checks the window handle.
    let _ = unsafe { ChangeWindowMessageFilterEx(hwnd, message, MSGFLT_ALLOW, None) };
}

pub(crate) fn wake_message_loop(hwnd: HWND) {
    // SAFETY: WM_NULL takes no pointer arguments.
    let _ = unsafe { PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0)) };
}
