use std::rc::Rc;

use windows::Win32::UI::WindowsAndMessaging::{BS_3STATE, WINDOW_STYLE, WS_GROUP, WS_TABSTOP};

use super::check_box::Toggle;
use crate::control::Entry;
use crate::sys;
use crate::sys::paint::Painter;
use crate::window::Ui;

/// A check box with an indeterminate state, eg. for a "Select all" box when only some items are
/// checked.
#[derive(Clone)]
pub struct TriStateCheckBox {
    entry: Rc<Entry<Toggle>>,
}

impl TriStateCheckBox {
    /// Send `message` to [`App::handle_message`](crate::App::handle_message) when clicked. The
    /// state stays unchanged until the application calls [`set_state`](Self::set_state).
    #[must_use]
    #[track_caller]
    pub fn on_click<M: Clone + 'static>(self, message: M) -> Self {
        self.entry.set_message(message);
        self
    }

    /// Return `Some(true)` for checked, `Some(false)` for unchecked and `None` for indeterminate.
    pub fn state(&self) -> Option<bool> {
        self.entry
            .hwnd()
            .map_or(Some(false), sys::control::check_state)
    }

    /// Set the displayed state without sending a click message. Use `None` for indeterminate.
    pub fn set_state(&self, state: Option<bool>) {
        if let Some(hwnd) = self.entry.hwnd() {
            sys::control::set_check_state(hwnd, state);
        }
    }
}

super::common!(TriStateCheckBox);

impl<Msg: Clone + 'static> Ui<Msg> {
    /// Create an initially unchecked three-state box labelled `text`.
    pub fn tri_state_check_box(&self, text: &str) -> TriStateCheckBox {
        TriStateCheckBox {
            entry: self.create_control(
                text,
                Toggle {
                    style: WINDOW_STYLE(BS_3STATE as u32) | WS_GROUP | WS_TABSTOP,
                    painter: Painter::CheckBox,
                },
            ),
        }
    }
}
