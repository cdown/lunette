use std::any::Any;
use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, IsWindowEnabled, SetFocus};
use windows::Win32::UI::Shell::NIN_SELECT;
use windows::Win32::UI::WindowsAndMessaging::{
    DC_HASDEFID, DM_GETDEFID, DM_SETDEFID, DefWindowProcW, GetNextDlgTabItem, GetParent, IDCANCEL,
    IsChild, PBT_POWERSETTINGCHANGE, SB_THUMBPOSITION, SC_MINIMIZE, SIZE_MINIMIZED, WA_INACTIVE,
    WM_ACTIVATE, WM_CLOSE, WM_COMMAND, WM_COMPAREITEM, WM_CONTEXTMENU, WM_CTLCOLORBTN,
    WM_CTLCOLOREDIT, WM_CTLCOLORLISTBOX, WM_CTLCOLORSTATIC, WM_DELETEITEM, WM_DESTROY,
    WM_DPICHANGED, WM_DRAWITEM, WM_ENDSESSION, WM_ENTERSIZEMOVE, WM_ERASEBKGND, WM_EXITSIZEMOVE,
    WM_MEASUREITEM, WM_NCDESTROY, WM_NOTIFY, WM_POWERBROADCAST, WM_SETTINGCHANGE, WM_SIZE,
    WM_SYSCOLORCHANGE, WM_SYSCOMMAND, WM_THEMECHANGED, WM_VSCROLL,
};

use crate::control::Notification;
use crate::place;
use crate::state::{self, Event, WindowState};
use crate::sys;

thread_local! {
    static PANIC: RefCell<Option<Box<dyn Any + Send>>> = const { RefCell::new(None) };
}

// Other processes can send these messages. Never dereference pointers in the parameters.
//
// Unwinding across the Win32 callback would abort the process. Resume the panic in the message
// loop and skip dispatch for the poisoned window.
pub(crate) extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if let Some(state) = state::lookup_or_register(hwnd)
        && !state.is_poisoned()
    {
        match catch_unwind(AssertUnwindSafe(|| {
            dispatch_message(&state, message, wparam, lparam)
        })) {
            Ok(Some(result)) => return result,
            Ok(None) => {}
            Err(payload) => handle_window_panic(&state, hwnd, payload),
        }
    }
    if message == WM_NCDESTROY {
        state::unregister(hwnd);
    }
    // SAFETY: Forward the original window procedure arguments unchanged.
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}

fn dispatch_message(
    state: &WindowState,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> Option<LRESULT> {
    handle_window_message(state, message, wparam, lparam)
        .or_else(|| handle_display_message(state, message, wparam))
        .or_else(|| handle_system_message(state, message, wparam, lparam))
}

fn handle_window_message(
    state: &WindowState,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> Option<LRESULT> {
    match message {
        WM_CLOSE => {
            state.queue_event(Event::Close);
            Some(LRESULT(0))
        }
        WM_SYSCOMMAND
            if wparam.0 & 0xfff0 == SC_MINIMIZE as usize && state.options.on_minimise.is_some() =>
        {
            state.queue_event(Event::Minimise);
            Some(LRESULT(0))
        }
        // Win+M can bypass SC_MINIMIZE. By WM_SIZE the window is already minimised.
        WM_SIZE if wparam.0 == SIZE_MINIMIZED as usize && state.options.on_minimise.is_some() => {
            state.queue_event(Event::Minimise);
            None
        }
        // The spinner resets to zero after each step, so the sign gives the direction.
        WM_VSCROLL if low_word(wparam.0) == SB_THUMBPOSITION.0 as u16 => {
            let up = high_word(wparam.0) as i16 > 0;
            state.handle_spin(HWND(lparam.0 as *mut _), up);
            Some(LRESULT(0))
        }
        // A nonzero lParam identifies a control notification.
        WM_COMMAND if lparam.0 != 0 => {
            let code = u32::from(high_word(wparam.0));
            state.handle_notification(low_word(wparam.0), Notification::Command(code));
            Some(LRESULT(0))
        }
        WM_NOTIFY => {
            state.handle_notification(low_word(wparam.0), Notification::Notify);
            Some(LRESULT(0))
        }
        // Escape generates IDCANCEL even without a cancel button.
        WM_COMMAND if low_word(wparam.0) == IDCANCEL.0 as u16 => {
            state.handle_escape();
            Some(LRESULT(0))
        }
        DM_GETDEFID => Some(LRESULT(
            state
                .default_button_id()
                .map_or(0, |id| (DC_HASDEFID as isize) << 16 | id as isize),
        )),
        // Keep the default button set by the application.
        DM_SETDEFID => Some(LRESULT(1)),
        WM_ENTERSIZEMOVE => {
            state.set_dragging(true);
            None
        }
        WM_EXITSIZEMOVE => {
            state.set_dragging(false);
            None
        }
        WM_ACTIVATE => {
            let hwnd = state.hwnd()?;
            if low_word(wparam.0) == WA_INACTIVE as u16 {
                state.save_focus(focused_child(hwnd));
            } else {
                restore_focus(hwnd, state.saved_focus());
            }
            Some(LRESULT(0))
        }
        _ => None,
    }
}

fn low_word(value: usize) -> u16 {
    value as u16
}

fn high_word(value: usize) -> u16 {
    (value >> 16) as u16
}

fn handle_display_message(state: &WindowState, message: u32, wparam: WPARAM) -> Option<LRESULT> {
    match message {
        WM_DPICHANGED => {
            let dpi = u32::from(low_word(wparam.0));
            if (48..=1920).contains(&dpi) {
                place::rescale(state, dpi);
            }
            Some(LRESULT(0))
        }
        // The setting name is an untrusted pointer. Recheck both font and theme.
        WM_SETTINGCHANGE => {
            place::refresh_font(state);
            state.apply_theme();
            None
        }
        WM_THEMECHANGED | WM_SYSCOLORCHANGE => {
            state.apply_theme();
            None
        }
        WM_ERASEBKGND => state.erase_background(wparam),
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => state.set_control_colours(wparam),
        // Disabled edit controls send WM_CTLCOLORSTATIC.
        WM_CTLCOLORLISTBOX | WM_CTLCOLOREDIT => state.set_field_colours(wparam),
        // DefWindowProcW would dereference lParam for these owner-draw messages.
        WM_DRAWITEM | WM_MEASUREITEM | WM_COMPAREITEM | WM_DELETEITEM => Some(LRESULT(0)),
        _ => None,
    }
}

fn handle_system_message(
    state: &WindowState,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> Option<LRESULT> {
    match message {
        sys::tray::CALLBACK => {
            let event = u32::from(low_word(lparam.0 as usize));
            // NIN_KEYSELECT is NIN_SELECT with the low bit set.
            if event & !1 == NIN_SELECT {
                state.queue_event(Event::TrayClick);
            } else if event == WM_CONTEXTMENU {
                // Screen coordinates can be negative on secondary monitors.
                let x = i32::from(low_word(wparam.0) as i16);
                let y = i32::from(high_word(wparam.0) as i16);
                state.show_tray_menu(x, y);
            }
            Some(LRESULT(0))
        }
        WM_POWERBROADCAST => {
            if wparam.0 == PBT_POWERSETTINGCHANGE as usize {
                state.on_power_plan_change();
            }
            Some(LRESULT(1))
        }
        message if message == sys::instance::request_message() => {
            state.handle_request(wparam.0 as u32);
            Some(LRESULT(0))
        }
        message if message == sys::tray::taskbar_created() => {
            state.add_tray_icon();
            Some(LRESULT(0))
        }
        WM_DESTROY => {
            state.remove_tray_icon();
            None
        }
        // Shutdown can skip WM_DESTROY.
        WM_ENDSESSION if wparam.0 != 0 => {
            state.remove_tray_icon();
            None
        }
        _ => None,
    }
}

fn focused_child(hwnd: HWND) -> Option<HWND> {
    // SAFETY: GetFocus only queries the calling thread.
    let focus = unsafe { GetFocus() };
    // SAFETY: Windows checks both window handles.
    (focus != HWND::default() && unsafe { IsChild(hwnd, focus) }.as_bool()).then_some(focus)
}

fn restore_focus(hwnd: HWND, saved: Option<HWND>) {
    let target = saved
        // SAFETY: Windows checks both window handles.
        .filter(|&saved| unsafe { IsChild(hwnd, saved) }.as_bool())
        // SAFETY: Windows checks the window handle.
        .filter(|&saved| unsafe { IsWindowEnabled(saved) }.as_bool())
        // SAFETY: Windows checks the window handle.
        .or_else(|| unsafe { GetNextDlgTabItem(hwnd, None, false) }.ok());
    if let Some(target) = target {
        // SAFETY: Windows checks the window handle.
        let _ = unsafe { SetFocus(Some(target)) };
    }
}

fn handle_window_panic(state: &WindowState, hwnd: HWND, payload: Box<dyn Any + Send>) {
    PANIC.with_borrow_mut(|panic| _ = panic.get_or_insert(payload));
    state.poison();
    state.request_destroy();
    sys::window::wake_message_loop(hwnd);
}

pub(crate) fn handle_control_panic(control: HWND, payload: Box<dyn Any + Send>) {
    // SAFETY: Windows checks the window handle.
    let parent = unsafe { GetParent(control) }.ok();
    match parent.and_then(|parent| Some((parent, state::lookup(parent)?))) {
        Some((parent, state)) => handle_window_panic(&state, parent, payload),
        None => PANIC.with_borrow_mut(|panic| _ = panic.get_or_insert(payload)),
    }
}

pub(crate) fn take_panic() -> Option<Box<dyn Any + Send>> {
    PANIC.take()
}

#[cfg(all(test, feature = "testing"))]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use windows::Win32::UI::WindowsAndMessaging::{
        PBT_POWERSETTINGCHANGE, WM_DPICHANGED, WM_DRAWITEM, WM_NOTIFY, WM_POWERBROADCAST,
        WM_SETTINGCHANGE,
    };

    use crate::control::{Class, Control, Entry};
    use crate::layout::SizeHint;
    use crate::sys::font::Font;
    use crate::sys::inspect;
    use crate::testing::Harness;
    use crate::{App, LayoutNode, Window, column};

    struct Blank;

    impl App for Blank {
        type Message = ();

        fn layout(&self) -> LayoutNode {
            column!["Hello"]
        }

        fn handle_message(&mut self, (): (), _: &Window<()>) {}
    }

    #[test]
    fn ignore_untrusted_message_pointers() {
        let builder = Window::builder("lunette test").on_power_plan_change(());
        let mut harness = Harness::start(builder, |_| Blank);
        let hwnd = harness.window().hwnd().unwrap();
        for (message, wparam) in [
            (WM_NOTIFY, 100),
            (WM_DPICHANGED, 0x0060_0060),
            (WM_POWERBROADCAST, PBT_POWERSETTINGCHANGE as usize),
            (WM_DRAWITEM, 100),
            (WM_SETTINGCHANGE, 0),
        ] {
            inspect::post_message(hwnd, message, wparam, 16);
        }
        harness.run_until_idle();
        harness.assert_layout();
    }

    struct Faulty(Rc<Cell<bool>>);

    impl Control for Faulty {
        fn class(&self) -> Class {
            Class {
                name: "STATIC",
                ..Class::default()
            }
        }

        fn size_hint(&self, _: &Entry, _: &Font) -> SizeHint {
            assert!(!self.0.get(), "test panic in size_hint");
            SizeHint::default()
        }
    }

    #[test]
    #[should_panic(expected = "test panic in size_hint")]
    fn resume_panic_in_message_loop() {
        let fault = Rc::new(Cell::new(false));
        let mut harness = Harness::start(Window::builder("lunette test"), |ui| {
            ui.create_control("", Faulty(Rc::clone(&fault)));
            Blank
        });
        fault.set(true);
        harness.set_dpi(192);
    }
}
