use windows::Win32::Foundation::HWND;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{
    BST_CHECKED, BST_INDETERMINATE, BST_UNCHECKED, CB_SETMINVISIBLE, COMBOBOXINFO,
    DLG_BUTTON_CHECK_STATE, EM_SETLIMITTEXT, EM_SETSEL, GetComboBoxInfo, UDM_SETBUDDY,
    UDM_SETPOS32, UDM_SETRANGE32,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetFocus, IsWindowEnabled, SetFocus,
};
use windows::Win32::UI::WindowsAndMessaging::{
    BM_GETCHECK, BM_SETCHECK, BM_SETSTYLE, BS_DEFPUSHBUTTON, BeginDeferWindowPos, CB_ADDSTRING,
    CB_GETCURSEL, CB_RESETCONTENT, CB_SETCURSEL, CreateWindowExW, DeferWindowPos,
    EndDeferWindowPos, GetNextDlgTabItem, GetParent, HMENU, HWND_TOP, LB_ADDSTRING, LB_GETCURSEL,
    LB_RESETCONTENT, LB_SETCURSEL, SW_HIDE, SW_SHOWNA, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_NOZORDER, SetWindowPos, SetWindowTextW, ShowWindow, WM_COPY, WM_SETFONT, WS_CHILD,
    WS_VISIBLE,
};
use windows::core::HSTRING;

use crate::control::Class;
use crate::error::Result;
use crate::layout::Rect;
use crate::sys::font::Font;
use crate::sys::send::{send, send_text};

pub(crate) fn create(parent: HWND, class: &Class, text: &str, id: u16) -> Result<HWND> {
    // SAFETY: NULL requests the current executable without incrementing its reference count.
    let instance = unsafe { GetModuleHandleW(None) }?;
    // SAFETY: The class and text are NUL-terminated and live through CreateWindowExW. With WS_CHILD
    // the HMENU argument encodes a control ID.
    let hwnd = unsafe {
        CreateWindowExW(
            class.ex_style,
            &HSTRING::from(class.name),
            &HSTRING::from(text),
            WS_CHILD | WS_VISIBLE | class.style,
            0,
            0,
            0,
            0,
            Some(parent),
            Some(HMENU(usize::from(id) as *mut _)),
            Some(instance.into()),
            None,
        )
    }?;
    Ok(hwnd)
}

// WM_SETFONT does not transfer ownership. Keep the font alive until replaced.
pub(crate) fn set_font(hwnd: HWND, font: &Font) {
    send(hwnd, WM_SETFONT, font.handle().0 as usize, 0);
}

pub(crate) fn set_text(hwnd: HWND, text: &str) {
    // SAFETY: Windows checks the window handle, and the text lives until the call returns.
    let _ = unsafe { SetWindowTextW(hwnd, &HSTRING::from(text)) };
}

pub(crate) fn init_spinner(spinner: HWND, edit: HWND) {
    send(spinner, UDM_SETBUDDY, edit.0 as usize, 0);
    send(spinner, UDM_SETRANGE32, -1i32 as usize, 1);
    reset_spinner(spinner);
}

// Reset after each step so either direction is available again.
pub(crate) fn reset_spinner(spinner: HWND) {
    send(spinner, UDM_SETPOS32, 0, 0);
}

pub(crate) fn copy_all(hwnd: HWND) {
    send(hwnd, EM_SETSEL, 0, -1);
    send(hwnd, WM_COPY, 0, 0);
}

pub(crate) fn limit_text(hwnd: HWND, chars: u32) {
    send(hwnd, EM_SETLIMITTEXT, chars as usize, 0);
}

pub(crate) fn set_enabled(hwnd: HWND, enabled: bool) {
    if !enabled {
        advance_focus(hwnd);
    }
    // SAFETY: Windows checks the window handle.
    let _ = unsafe { EnableWindow(hwnd, enabled) };
}

pub(crate) fn set_visible(hwnd: HWND, visible: bool) {
    if !visible {
        advance_focus(hwnd);
    }
    let command = if visible { SW_SHOWNA } else { SW_HIDE };
    // SAFETY: Windows checks the window handle.
    let _ = unsafe { ShowWindow(hwnd, command) };
}

// Tab stops working if the focused control is hidden or disabled without moving focus first.
fn advance_focus(hwnd: HWND) {
    // SAFETY: GetFocus only queries the calling thread.
    if unsafe { GetFocus() } == hwnd
        // SAFETY: Windows checks the window handle.
        && let Ok(parent) = unsafe { GetParent(hwnd) }
        // SAFETY: Windows checks both window handles.
        && let Ok(next) = unsafe { GetNextDlgTabItem(parent, Some(hwnd), false) }
        && next != hwnd
    {
        // SAFETY: Windows checks the window handle.
        let _ = unsafe { SetFocus(Some(next)) };
    }
}

pub(crate) fn is_enabled(hwnd: HWND) -> bool {
    // SAFETY: Windows checks the window handle.
    unsafe { IsWindowEnabled(hwnd) }.as_bool()
}

pub(crate) fn check_state(hwnd: HWND) -> Option<bool> {
    match DLG_BUTTON_CHECK_STATE(send(hwnd, BM_GETCHECK, 0, 0) as u32) {
        BST_CHECKED => Some(true),
        BST_INDETERMINATE => None,
        _ => Some(false),
    }
}

pub(crate) fn set_check_state(hwnd: HWND, state: Option<bool>) {
    let state = match state {
        Some(true) => BST_CHECKED,
        Some(false) => BST_UNCHECKED,
        None => BST_INDETERMINATE,
    };
    send(hwnd, BM_SETCHECK, state.0 as usize, 0);
}

pub(crate) struct ItemMessages {
    clear: u32,
    add: u32,
    select: u32,
    selected: u32,
}

pub(crate) const COMBO_BOX: ItemMessages = ItemMessages {
    clear: CB_RESETCONTENT,
    add: CB_ADDSTRING,
    select: CB_SETCURSEL,
    selected: CB_GETCURSEL,
};

pub(crate) const LIST_BOX: ItemMessages = ItemMessages {
    clear: LB_RESETCONTENT,
    add: LB_ADDSTRING,
    select: LB_SETCURSEL,
    selected: LB_GETCURSEL,
};

impl ItemMessages {
    pub(crate) fn replace_items(&self, hwnd: HWND, items: &[String]) {
        send(hwnd, self.clear, 0, 0);
        for item in items {
            send_text(hwnd, self.add, item);
        }
    }

    pub(crate) fn select(&self, hwnd: HWND, index: usize) {
        send(hwnd, self.select, index, 0);
    }

    pub(crate) fn selected(&self, hwnd: HWND) -> Option<usize> {
        usize::try_from(send(hwnd, self.selected, 0, 0)).ok()
    }
}

pub(crate) fn combo_list_hwnd(hwnd: HWND) -> Option<HWND> {
    let mut info = COMBOBOXINFO {
        cbSize: size_of::<COMBOBOXINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: cbSize matches the writable COMBOBOXINFO buffer.
    unsafe { GetComboBoxInfo(hwnd, &raw mut info) }.ok()?;
    (!info.hwndList.is_invalid()).then_some(info.hwndList)
}

pub(crate) fn set_combo_min_visible(hwnd: HWND, items: u16) {
    send(hwnd, CB_SETMINVISIBLE, usize::from(items), 0);
}

pub(crate) fn set_default_style(hwnd: HWND) {
    send(hwnd, BM_SETSTYLE, BS_DEFPUSHBUTTON as usize, 1);
}

pub(crate) fn set_tab_order(order: &[HWND]) {
    let mut above = HWND_TOP;
    for &hwnd in order {
        // SAFETY: Windows checks both window handles.
        let _ = unsafe {
            SetWindowPos(
                hwnd,
                Some(above),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            )
        };
        above = hwnd;
    }
}

pub(crate) struct Placement {
    pub(crate) hwnd: HWND,
    pub(crate) rect: Rect,
}

pub(crate) fn place(placements: &[Placement]) {
    // SAFETY: The count is a capacity hint, independent of the placements buffer.
    let Ok(mut batch) = (unsafe { BeginDeferWindowPos(placements.len() as i32) }) else {
        return;
    };
    for &Placement { hwnd, rect } in placements {
        // SAFETY: batch is the last successful handle. Stop immediately on failure.
        match unsafe {
            DeferWindowPos(
                batch,
                hwnd,
                None,
                rect.x,
                rect.y,
                rect.width,
                rect.height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            )
        } {
            Ok(next) => batch = next,
            // DeferWindowPos frees the batch on failure.
            Err(_) => return,
        }
    }
    // SAFETY: Commit the final valid batch handle once.
    let _ = unsafe { EndDeferWindowPos(batch) };
}
