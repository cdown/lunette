use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    COLOR_WINDOW, COLOR_WINDOWTEXT, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC,
    DeleteObject, GetDC, GetSysColor, ReleaseDC, SelectObject,
};
use windows::Win32::UI::Controls::{
    BP_CHECKBOX, CBS_CHECKEDNORMAL, CBS_UNCHECKEDNORMAL, HIMAGELIST, ILC_COLOR32, ImageList_Add,
    ImageList_Create, ImageList_Destroy, LIST_VIEW_ITEM_STATE_FLAGS, LVCF_WIDTH, LVCOLUMNW,
    LVIF_TEXT, LVIS_STATEIMAGEMASK, LVITEMW, LVM_DELETEALLITEMS, LVM_GETITEMSTATE, LVM_GETNEXTITEM,
    LVM_INSERTCOLUMNW, LVM_INSERTITEMW, LVM_SETBKCOLOR, LVM_SETCOLUMNWIDTH,
    LVM_SETEXTENDEDLISTVIEWSTYLE, LVM_SETIMAGELIST, LVM_SETITEMSTATE, LVM_SETTEXTBKCOLOR,
    LVM_SETTEXTCOLOR, LVNI_SELECTED, LVS_EX_CHECKBOXES, LVS_EX_DOUBLEBUFFER, LVS_EX_FULLROWSELECT,
    LVSIL_STATE,
};
#[cfg(feature = "testing")]
use windows::Win32::UI::Controls::{LVIS_FOCUSED, LVIS_SELECTED, LVM_ENSUREVISIBLE};
use windows::Win32::UI::WindowsAndMessaging::GetClientRect;
#[cfg(all(test, feature = "testing"))]
use windows::Win32::UI::WindowsAndMessaging::{GWL_STYLE, GetWindowLongPtrW, WS_HSCROLL};
use windows::core::{HSTRING, PWSTR};

use crate::sys::send::{send, send_struct};
use crate::sys::theme::{Brush, ButtonTheme};
use crate::theme::Dark;

// State image indices start at 1 in bits 12-15. Zero means no image.
const CHECKED: u32 = 2 << 12;
const UNCHECKED: u32 = 1 << 12;

pub(crate) fn init(list: HWND) {
    let style = (LVS_EX_CHECKBOXES | LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER) as usize;
    send(list, LVM_SETEXTENDEDLISTVIEWSTYLE, style, style as isize);
    let column = LVCOLUMNW {
        mask: LVCF_WIDTH,
        cx: 0,
        ..Default::default()
    };
    send_struct(list, LVM_INSERTCOLUMNW, 0, &column);
}

pub(crate) fn set_colours(list: HWND, dark: bool) {
    let (background, text) = if dark {
        (Dark::FIELD, Dark::TEXT)
    } else {
        // SAFETY: COLOR_WINDOW is a predefined system colour index.
        let background = unsafe { GetSysColor(COLOR_WINDOW) };
        // SAFETY: COLOR_WINDOWTEXT is a predefined system colour index.
        (background, unsafe { GetSysColor(COLOR_WINDOWTEXT) })
    };
    send(list, LVM_SETBKCOLOR, 0, background as isize);
    send(list, LVM_SETTEXTBKCOLOR, 0, background as isize);
    send(list, LVM_SETTEXTCOLOR, 0, text as isize);
    draw_check_boxes(list, background);
}

// List views cache the check box images at creation, before the dark theme is applied.
fn draw_check_boxes(list: HWND, background: u32) {
    let Some(theme) = ButtonTheme::open(list) else {
        return;
    };
    let size = theme.size(BP_CHECKBOX.0, CBS_UNCHECKEDNORMAL.0);
    let rect = RECT {
        left: 0,
        top: 0,
        right: size.cx,
        bottom: size.cy,
    };
    let background = Brush::solid(background);
    // SAFETY: The list view takes ownership of this image list on LVM_SETIMAGELIST.
    let images = unsafe { ImageList_Create(size.cx, size.cy, ILC_COLOR32, 2, 0) };
    // SAFETY: NULL requests the screen DC. ReleaseDC below uses the same argument.
    let screen = unsafe { GetDC(None) };
    // SAFETY: The source DC remains valid until ReleaseDC. Delete the memory DC after use.
    let dc = unsafe { CreateCompatibleDC(Some(screen)) };
    // Must match the state image indices above.
    for state in [CBS_UNCHECKEDNORMAL.0, CBS_CHECKEDNORMAL.0] {
        // SAFETY: The source DC remains valid until ReleaseDC. The caller owns the bitmap.
        let bitmap = unsafe { CreateCompatibleBitmap(screen, size.cx, size.cy) };
        // SAFETY: GDI validates both handles. The bitmap is selected into this DC only.
        let previous = unsafe { SelectObject(dc, bitmap.into()) };
        background.fill(dc, rect);
        theme.draw(dc, BP_CHECKBOX.0, state, rect);
        // SAFETY: Restore the original bitmap before deleting its replacement.
        unsafe { SelectObject(dc, previous) };
        // SAFETY: ImageList_Add copies the unselected bitmap before returning.
        unsafe { ImageList_Add(images, bitmap, None) };
        // SAFETY: The bitmap is owned here and no longer selected.
        let _ = unsafe { DeleteObject(bitmap.into()) };
    }
    // SAFETY: The memory DC is owned here and no longer in use.
    let _ = unsafe { DeleteDC(dc) };
    // SAFETY: Release the borrowed DC once using the same HWND as GetDC.
    unsafe { ReleaseDC(None, screen) };
    let previous = send(
        list,
        LVM_SETIMAGELIST,
        LVSIL_STATE as usize,
        images.0 as isize,
    );
    if previous != 0 {
        // SAFETY: LVM_SETIMAGELIST transfers the previous image list back to the caller.
        let _ = unsafe { ImageList_Destroy(Some(HIMAGELIST(previous))) };
    }
}

pub(crate) fn fit_column(list: HWND) {
    let mut client = RECT::default();
    // SAFETY: client is writable RECT storage. Windows validates the HWND.
    let _ = unsafe { GetClientRect(list, &raw mut client) };
    send(list, LVM_SETCOLUMNWIDTH, 0, client.right as isize);
}

pub(crate) fn clear(list: HWND) {
    send(list, LVM_DELETEALLITEMS, 0, 0);
}

pub(crate) fn insert(list: HWND, index: usize, text: &str) {
    let text = HSTRING::from(text);
    let item = LVITEMW {
        mask: LVIF_TEXT,
        iItem: index as i32,
        // LVM_INSERTITEMW only reads pszText despite the mutable pointer.
        pszText: PWSTR(text.as_ptr().cast_mut()),
        ..Default::default()
    };
    send_struct(list, LVM_INSERTITEMW, 0, &item);
}

fn set_state(list: HWND, index: usize, state: u32, mask: u32) {
    let item = LVITEMW {
        state: LIST_VIEW_ITEM_STATE_FLAGS(state),
        stateMask: LIST_VIEW_ITEM_STATE_FLAGS(mask),
        ..Default::default()
    };
    send_struct(list, LVM_SETITEMSTATE, index, &item);
}

pub(crate) fn set_checked(list: HWND, index: usize, checked: bool) {
    let image = if checked { CHECKED } else { UNCHECKED };
    set_state(list, index, image, LVIS_STATEIMAGEMASK.0);
}

pub(crate) fn is_checked(list: HWND, index: usize) -> bool {
    let mask = LVIS_STATEIMAGEMASK.0;
    send(list, LVM_GETITEMSTATE, index, mask as isize) as u32 & mask == CHECKED
}

pub(crate) fn selected(list: HWND) -> Option<usize> {
    // Start at -1 to include item 0.
    usize::try_from(send(
        list,
        LVM_GETNEXTITEM,
        usize::MAX,
        LVNI_SELECTED as isize,
    ))
    .ok()
}

#[cfg(feature = "testing")]
pub(crate) fn select(list: HWND, index: usize) {
    let flags = LVIS_SELECTED.0 | LVIS_FOCUSED.0;
    set_state(list, index, flags, flags);
    send(list, LVM_ENSUREVISIBLE, index, 0);
}

#[cfg(all(test, feature = "testing"))]
pub(crate) fn has_horizontal_scrollbar(list: HWND) -> bool {
    // SAFETY: Windows checks the window handle.
    let style = unsafe { GetWindowLongPtrW(list, GWL_STYLE) } as u32;
    style & WS_HSCROLL.0 != 0
}
