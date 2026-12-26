use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::MapWindowPoints;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, SetFocus, SetKeyboardState, VIRTUAL_KEY, VK_DOWN, VK_RETURN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    BM_CLICK, CB_SETCURSEL, CBN_SELCHANGE, FindWindowW, GW_CHILD, GW_HWNDNEXT, GetClientRect,
    GetDlgCtrlID, GetParent, GetWindow, GetWindowRect, LB_SETCURSEL, LBN_SELCHANGE, PostMessageW,
    SC_MINIMIZE, WM_CHAR, WM_COMMAND, WM_DPICHANGED, WM_KEYDOWN, WM_KEYUP, WM_SYSCHAR,
    WM_SYSCOMMAND,
};
use windows::core::w;

use crate::layout::{Rect, Size};
use crate::sys;
use crate::sys::send::{send, send_struct};

pub(crate) fn child_rect(child: HWND) -> Rect {
    let mut rect = RECT::default();
    // SAFETY: rect is writable RECT storage. Windows validates the HWND.
    let _ = unsafe { GetWindowRect(child, &raw mut rect) };
    // SAFETY: Windows checks the window handle.
    let parent = unsafe { GetParent(child) }.ok();
    let mut corner = [POINT {
        x: rect.left,
        y: rect.top,
    }];
    // SAFETY: The slice supplies the number of writable POINTs.
    unsafe { MapWindowPoints(None, parent, &mut corner) };
    Rect {
        x: corner[0].x,
        y: corner[0].y,
        width: rect.right - rect.left,
        height: rect.bottom - rect.top,
    }
}

pub(crate) fn client_size(hwnd: HWND) -> Size {
    let mut rect = RECT::default();
    // SAFETY: rect is writable RECT storage. Windows validates the HWND.
    let _ = unsafe { GetClientRect(hwnd, &raw mut rect) };
    Size {
        width: rect.right,
        height: rect.bottom,
    }
}

pub(crate) fn children(parent: HWND) -> Vec<HWND> {
    let sibling = |hwnd, relation| {
        // SAFETY: Windows checks the window handle.
        unsafe { GetWindow(hwnd, relation) }.ok()
    };
    std::iter::successors(sibling(parent, GW_CHILD), |child| {
        sibling(*child, GW_HWNDNEXT)
    })
    .collect()
}

pub(crate) fn set_focus(hwnd: HWND) {
    // SAFETY: Windows checks the window handle.
    let _ = unsafe { SetFocus(Some(hwnd)) };
}

pub(crate) fn focused_window() -> Option<HWND> {
    // SAFETY: GetFocus only queries the calling thread.
    let focus = unsafe { GetFocus() };
    (!focus.is_invalid()).then_some(focus)
}

pub(crate) fn click(hwnd: HWND) {
    send(hwnd, BM_CLICK, 0, 0);
}

pub(crate) fn choose_from_combo_box(hwnd: HWND, index: usize) {
    send(hwnd, CB_SETCURSEL, index, 0);
    notify_parent(hwnd, CBN_SELCHANGE);
}

pub(crate) fn choose_from_list_box(hwnd: HWND, index: usize) {
    send(hwnd, LB_SETCURSEL, index, 0);
    notify_parent(hwnd, LBN_SELCHANGE);
}

// CB_SETCURSEL and LB_SETCURSEL do not send selection notifications.
fn notify_parent(control: HWND, notification: u32) {
    // SAFETY: Windows checks the window handle.
    let id = unsafe { GetDlgCtrlID(control) } as usize;
    // SAFETY: Windows checks the window handle.
    if let Ok(parent) = unsafe { GetParent(control) } {
        let wparam = (notification as usize) << 16 | id;
        send(parent, WM_COMMAND, wparam, control.0 as isize);
    }
}

pub(crate) fn post_message(hwnd: HWND, message: u32, wparam: usize, lparam: isize) {
    // SAFETY: Test messages carry values or unused pointer parameters. The receiver never
    // dereferences them.
    let _ = unsafe { PostMessageW(Some(hwnd), message, WPARAM(wparam), LPARAM(lparam)) };
}

pub(crate) fn press_key(hwnd: HWND, key: VIRTUAL_KEY) {
    post_message(hwnd, WM_KEYDOWN, usize::from(key.0), 1);
    post_message(hwnd, WM_KEYUP, usize::from(key.0), 1);
}

pub(crate) fn type_character(hwnd: HWND, unit: u16) {
    post_message(hwnd, WM_CHAR, usize::from(unit), 1);
}

pub(crate) fn press_alt(hwnd: HWND, letter: char) {
    const ALT_IS_DOWN: isize = 1 << 29;
    post_message(hwnd, WM_SYSCHAR, letter as usize, 1 | ALT_IS_DOWN);
}

pub(crate) fn hold_shift(held: bool) {
    let mut keys = [0u8; 256];
    keys[usize::from(VK_SHIFT.0)] = if held { 0x80 } else { 0 };
    // SAFETY: SetKeyboardState reads exactly 256 bytes.
    let _ = unsafe { SetKeyboardState(&keys) };
}

pub(crate) fn set_dpi(hwnd: HWND, dpi: u32) {
    let wparam = (dpi as usize) << 16 | dpi as usize;
    send_struct(hwnd, WM_DPICHANGED, wparam, &RECT::default());
}

pub(crate) fn press_minimise(hwnd: HWND) {
    send(hwnd, WM_SYSCOMMAND, SC_MINIMIZE as usize, 0);
}

pub(crate) fn tray_event(hwnd: HWND, event: u32) {
    let icon = 1 << 16;
    send(hwnd, sys::tray::CALLBACK, 0, (icon | event) as isize);
}

// TrackPopupMenuEx blocks, so send keystrokes from a second thread. Serialise tests since
// FindWindowW only identifies the menu by class.
pub(crate) fn choose_from_menu(index: usize, show: impl FnOnce()) {
    static MENU_LOCK: Mutex<()> = Mutex::new(());
    let _guard = MENU_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let input_thread = thread::spawn(move || {
        let menu = wait_for("menu", || {
            // SAFETY: The class name is static.
            let menu = unsafe { FindWindowW(w!("#32768"), None) }.ok()?;
            sys::window::is_visible(menu).then_some(menu)
        });
        for _ in 0..=index {
            press_key(menu, VK_DOWN);
        }
        press_key(menu, VK_RETURN);
    });
    show();
    input_thread.join().expect("menu input thread panicked");
}

#[cfg(test)]
pub(crate) fn answer_task_dialog(title: &str, button: Option<usize>) -> thread::JoinHandle<()> {
    use windows::Win32::UI::Controls::TDM_CLICK_BUTTON;
    use windows::Win32::UI::WindowsAndMessaging::IDCANCEL;
    use windows::core::HSTRING;
    let title = HSTRING::from(title);
    thread::spawn(move || {
        let dialog = wait_for("task dialog", || {
            // SAFETY: The class name is static, and the title lives until the call returns.
            unsafe { FindWindowW(w!("#32770"), &title) }.ok()
        });
        let id = match button {
            Some(index) => sys::prompt::FIRST_BUTTON + index as i32,
            None => IDCANCEL.0,
        };
        send(dialog, TDM_CLICK_BUTTON.0 as u32, id as usize, 0);
    })
}

fn wait_for<T>(what: &str, find: impl Fn() -> Option<T>) -> T {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(found) = find() {
            return found;
        }
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(5));
    }
}

// Sorted pixel brightness, from 0 to 255.
#[cfg(test)]
pub(crate) fn brightness(hwnd: HWND) -> Vec<u32> {
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetPixel,
        ReleaseDC, SelectObject,
    };
    use windows::Win32::UI::WindowsAndMessaging::{PRF_CLIENT, PRF_ERASEBKGND, WM_PRINTCLIENT};
    let size = client_size(hwnd);
    // SAFETY: Windows checks the window handle. The DC is released below.
    let screen = unsafe { GetDC(Some(hwnd)) };
    // SAFETY: The source DC remains valid until ReleaseDC. Delete the memory DC after use.
    let dc = unsafe { CreateCompatibleDC(Some(screen)) };
    // SAFETY: The source DC remains valid until ReleaseDC. The caller owns the bitmap.
    let bitmap = unsafe { CreateCompatibleBitmap(screen, size.width, size.height) };
    // SAFETY: GDI validates both handles. The bitmap is selected into this DC only.
    let previous = unsafe { SelectObject(dc, bitmap.into()) };
    let flags = (PRF_CLIENT | PRF_ERASEBKGND) as isize;
    send(hwnd, WM_PRINTCLIENT, dc.0 as usize, flags);
    let mut brightness = Vec::new();
    for y in 0..size.height {
        for x in 0..size.width {
            // SAFETY: GDI checks the DC.
            let colour = unsafe { GetPixel(dc, x, y) }.0;
            let [red, green, blue, _] = colour.to_le_bytes().map(u32::from);
            brightness.push((red * 299 + green * 587 + blue * 114) / 1000);
        }
    }
    // SAFETY: Restore the original bitmap before deleting its replacement.
    unsafe { SelectObject(dc, previous) };
    // SAFETY: The bitmap is owned here and no longer selected.
    let _ = unsafe { DeleteObject(bitmap.into()) };
    // SAFETY: The memory DC is owned here and no longer in use.
    let _ = unsafe { DeleteDC(dc) };
    // SAFETY: Release the borrowed DC once using the same HWND as GetDC.
    unsafe { ReleaseDC(Some(hwnd), screen) };
    brightness.sort_unstable();
    brightness
}
