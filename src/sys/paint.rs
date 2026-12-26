//! Override dark mode painting for buttons, group boxes and labels. The default theme renders
//! disabled text almost as bright as enabled text.

use std::panic::{AssertUnwindSafe, catch_unwind};

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, DRAW_TEXT_FORMAT, DT_CALCRECT, DT_CENTER, DT_HIDEPREFIX, DT_SINGLELINE, DT_VCENTER,
    DT_WORDBREAK, DrawFocusRect, DrawTextW, EndPaint, HDC, HFONT, InvalidateRect, PAINTSTRUCT,
    SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::UI::Controls::{
    BP_CHECKBOX, BP_GROUPBOX, BP_PUSHBUTTON, BP_RADIOBUTTON, BST_HOT, CBS_CHECKEDNORMAL,
    CBS_MIXEDNORMAL, CBS_UNCHECKEDNORMAL, DrawThemeParentBackground, GBS_DISABLED, GBS_NORMAL,
    PBS_DEFAULTED, PBS_DISABLED, PBS_HOT, PBS_NORMAL, PBS_PRESSED, WM_MOUSELEAVE,
};
use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    BM_CLICK, BM_GETSTATE, BM_SETSTATE, BM_SETSTYLE, BS_DEFPUSHBUTTON, BS_TYPEMASK, BST_FOCUS,
    BST_PUSHED, GWL_STYLE, GetClientRect, GetDlgCtrlID, GetParent, GetWindowLongPtrW,
    UISF_HIDEACCEL, UISF_HIDEFOCUS, WM_CAPTURECHANGED, WM_ENABLE, WM_ERASEBKGND, WM_GETFONT,
    WM_KEYDOWN, WM_KEYUP, WM_KILLFOCUS, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_NCDESTROY,
    WM_PAINT, WM_PRINTCLIENT, WM_QUERYUISTATE, WM_SETFOCUS, WM_SETTEXT, WM_UPDATEUISTATE,
};

use crate::state;
use crate::sys;
use crate::sys::send::send;
use crate::sys::theme::ButtonTheme;
use crate::theme::Dark;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Painter {
    PushButton,
    CheckBox,
    RadioButton,
    Group,
    Label,
}

const SUBCLASS: usize = 0;

pub(crate) fn subclass(hwnd: HWND) {
    // SAFETY: The subclass callback has static lifetime and carries no borrowed data.
    let _ = unsafe { SetWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS, 0) };
}

fn painter(hwnd: HWND) -> Option<Painter> {
    // SAFETY: Windows checks the window handle.
    let parent = unsafe { GetParent(hwnd) }.ok()?;
    let window = state::lookup(parent)?;
    if !window.is_dark() {
        return None;
    }
    // SAFETY: Windows checks the window handle.
    let id = unsafe { GetDlgCtrlID(hwnd) };
    window.control_by_id(u16::try_from(id).ok()?)?.class.painter
}

extern "system" fn subclass_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    match catch_unwind(AssertUnwindSafe(|| {
        handle_paint_message(hwnd, message, wparam)
    })) {
        Ok(Some(result)) => return result,
        Ok(None) => {}
        Err(panic) => sys::procedure::handle_control_panic(hwnd, panic),
    }
    if message == WM_NCDESTROY {
        // SAFETY: Windows checks the window handle.
        let _ = unsafe { RemoveWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS) };
    }
    // SAFETY: Forward the original subclass callback arguments unchanged.
    let result = unsafe { DefSubclassProc(hwnd, message, wparam, lparam) };
    // Some controls repaint synchronously in light colours without sending WM_PAINT.
    if needs_repaint(message) && painter(hwnd).is_some() {
        // SAFETY: Windows checks the window handle.
        let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
    }
    result
}

fn handle_paint_message(hwnd: HWND, message: u32, wparam: WPARAM) -> Option<LRESULT> {
    let painter = painter(hwnd)?;
    match message {
        WM_PAINT => {
            let theme = ButtonTheme::open(hwnd)?;
            let mut paint = PAINTSTRUCT::default();
            // SAFETY: paint is writable PAINTSTRUCT storage for this WM_PAINT.
            let dc = unsafe { BeginPaint(hwnd, &raw mut paint) };
            PaintContext::new(hwnd, dc, theme).paint(painter);
            // SAFETY: Same HWND and PAINTSTRUCT as the matching BeginPaint.
            let _ = unsafe { EndPaint(hwnd, &raw const paint) };
            Some(LRESULT(0))
        }
        WM_PRINTCLIENT => {
            let theme = ButtonTheme::open(hwnd)?;
            PaintContext::new(hwnd, HDC(wparam.0 as *mut _), theme).paint(painter);
            Some(LRESULT(0))
        }
        WM_ERASEBKGND => Some(LRESULT(1)),
        _ => None,
    }
}

fn needs_repaint(message: u32) -> bool {
    matches!(
        message,
        BM_CLICK
            | BM_SETSTATE
            | BM_SETSTYLE
            | WM_SETFOCUS
            | WM_KILLFOCUS
            | WM_ENABLE
            | WM_UPDATEUISTATE
            | WM_SETTEXT
            | WM_MOUSEMOVE
            | WM_MOUSELEAVE
            | WM_LBUTTONDOWN
            | WM_LBUTTONUP
            | WM_KEYDOWN
            | WM_KEYUP
            | WM_CAPTURECHANGED
    )
}

struct PaintContext {
    hwnd: HWND,
    dc: HDC,
    theme: ButtonTheme,
    rect: RECT,
    enabled: bool,
    button_state: u32,
    ui_state: u32,
}

impl PaintContext {
    fn new(hwnd: HWND, dc: HDC, theme: ButtonTheme) -> Self {
        let mut rect = RECT::default();
        // SAFETY: rect is writable RECT storage. Windows validates the HWND.
        let _ = unsafe { GetClientRect(hwnd, &raw mut rect) };
        // SAFETY: Windows checks the window handle.
        let enabled = unsafe { IsWindowEnabled(hwnd) }.as_bool();
        Self {
            hwnd,
            dc,
            theme,
            rect,
            enabled,
            button_state: send(hwnd, BM_GETSTATE, 0, 0) as u32,
            ui_state: send(hwnd, WM_QUERYUISTATE, 0, 0) as u32,
        }
    }

    fn paint(&self, painter: Painter) {
        let font = HFONT(send(self.hwnd, WM_GETFONT, 0, 0) as *mut _);
        // SAFETY: GDI checks both handles. Restore the original font before returning.
        let previous = unsafe { SelectObject(self.dc, font.into()) };
        // SAFETY: GDI checks the DC.
        unsafe { SetBkMode(self.dc, TRANSPARENT) };
        match painter {
            Painter::PushButton => self.push_button(),
            Painter::CheckBox => self.check_box(BP_CHECKBOX.0),
            Painter::RadioButton => self.check_box(BP_RADIOBUTTON.0),
            Painter::Group => self.group(),
            Painter::Label => self.label(),
        }
        // SAFETY: previous is the object returned by SelectObject for this DC.
        unsafe { SelectObject(self.dc, previous) };
    }

    fn push_button(&self) {
        // SAFETY: Windows checks the window handle.
        let style = unsafe { GetWindowLongPtrW(self.hwnd, GWL_STYLE) } as i32;
        let state = if !self.enabled {
            PBS_DISABLED
        } else if self.is_pushed() {
            PBS_PRESSED
        } else if self.is_hot() {
            PBS_HOT
        } else if style & BS_TYPEMASK == BS_DEFPUSHBUTTON {
            PBS_DEFAULTED
        } else {
            PBS_NORMAL
        };
        self.draw_parent_background(self.rect);
        self.theme
            .draw(self.dc, BP_PUSHBUTTON.0, state.0, self.rect);
        let content_rect = self
            .theme
            .content_rect(self.dc, BP_PUSHBUTTON.0, state.0, self.rect);
        self.paint_text(content_rect, DT_SINGLELINE | DT_CENTER | DT_VCENTER);
        self.draw_focus_rect(content_rect);
    }

    // Check boxes and radio buttons share state IDs.
    fn check_box(&self, part: i32) {
        let normal = match sys::control::check_state(self.hwnd) {
            Some(false) => CBS_UNCHECKEDNORMAL,
            Some(true) => CBS_CHECKEDNORMAL,
            None => CBS_MIXEDNORMAL,
        };
        // Theme states are consecutive in normal, hot, pressed, disabled order.
        let offset = if !self.enabled {
            3
        } else if self.is_pushed() {
            2
        } else {
            i32::from(self.is_hot())
        };
        let state = normal.0 + offset;
        let size = self.theme.size(part, state);
        let square = self.centred_rect(self.rect.left, size);
        self.draw_parent_background(self.rect);
        self.theme.draw(self.dc, part, state, square);
        let text = self.centred_rect(square.right + self.gap(), self.text_size());
        self.paint_text(text, DT_SINGLELINE);
        self.draw_focus_rect(RECT {
            left: text.left - 1,
            right: text.right + 1,
            ..text
        });
    }

    // Repainting the interior would overwrite the controls inside the group.
    fn group(&self) {
        let size = self.text_size();
        let state = if self.enabled {
            GBS_NORMAL
        } else {
            GBS_DISABLED
        };
        let frame = RECT {
            top: self.rect.top + size.cy / 2,
            ..self.rect
        };
        self.theme.draw(self.dc, BP_GROUPBOX.0, state.0, frame);
        if size.cx == 0 {
            return;
        }
        let left = self.rect.left + 3 * self.gap();
        let title = RECT {
            left,
            top: self.rect.top,
            right: left + size.cx,
            bottom: self.rect.top + size.cy,
        };
        self.draw_parent_background(RECT {
            left: title.left - self.gap(),
            right: title.right + self.gap(),
            ..title
        });
        self.paint_text(title, DT_SINGLELINE);
    }

    fn label(&self) {
        self.draw_parent_background(self.rect);
        self.paint_text(self.rect, DT_WORDBREAK);
    }

    fn is_pushed(&self) -> bool {
        self.button_state & BST_PUSHED != 0
    }

    fn is_hot(&self) -> bool {
        self.button_state & BST_HOT != 0
    }

    fn gap(&self) -> i32 {
        (3 * sys::window::dpi(self.hwnd) as i32 + 48) / 96
    }

    fn centred_rect(&self, left: i32, size: SIZE) -> RECT {
        let top = self.rect.top + (self.rect.bottom - self.rect.top - size.cy) / 2;
        RECT {
            left,
            top,
            right: left + size.cx,
            bottom: top + size.cy,
        }
    }

    fn draw_parent_background(&self, rect: RECT) {
        // SAFETY: The RECT is valid for the call and Windows validates both handles.
        let _ = unsafe { DrawThemeParentBackground(self.hwnd, self.dc, Some(&raw const rect)) };
    }

    fn paint_text(&self, mut rect: RECT, format: DRAW_TEXT_FORMAT) {
        let colour = if self.enabled {
            Dark::TEXT
        } else {
            Dark::DISABLED
        };
        // SAFETY: GDI checks the DC.
        unsafe { SetTextColor(self.dc, COLORREF(colour)) };
        self.draw_text(&mut rect, format);
    }

    fn text_size(&self) -> SIZE {
        let mut rect = RECT::default();
        self.draw_text(&mut rect, DT_SINGLELINE | DT_CALCRECT);
        SIZE {
            cx: rect.right,
            cy: rect.bottom,
        }
    }

    fn draw_text(&self, rect: &mut RECT, format: DRAW_TEXT_FORMAT) {
        let mut text = sys::window::text_units(self.hwnd);
        let underline = if self.ui_state & UISF_HIDEACCEL == 0 {
            DRAW_TEXT_FORMAT(0)
        } else {
            DT_HIDEPREFIX
        };
        // SAFETY: GDI checks the DC. The mutable slice supplies the text length.
        unsafe { DrawTextW(self.dc, &mut text, rect, format | underline) };
    }

    fn draw_focus_rect(&self, rect: RECT) {
        if self.button_state & BST_FOCUS != 0 && self.ui_state & UISF_HIDEFOCUS == 0 {
            // SAFETY: GDI checks the DC and only reads the rectangle.
            let _ = unsafe { DrawFocusRect(self.dc, &raw const rect) };
        }
    }
}
