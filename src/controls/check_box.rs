use std::rc::Rc;

use windows::Win32::UI::WindowsAndMessaging::{
    BN_CLICKED, BS_AUTOCHECKBOX, WINDOW_STYLE, WS_GROUP, WS_TABSTOP,
};

use crate::control::{Class, Control, Entry, Notification};
use crate::layout::{Size, SizeHint};
use crate::sys;
use crate::sys::font::Font;
use crate::sys::paint::Painter;
use crate::window::Ui;

/// A check box that toggles automatically when clicked. For a mixed state use
/// [`TriStateCheckBox`](crate::TriStateCheckBox).
#[derive(Clone)]
pub struct CheckBox {
    entry: Rc<Entry<Toggle>>,
}

impl CheckBox {
    /// Send `message` to [`App::handle_message`](crate::App::handle_message) after the user toggles
    /// the box. Read the new state with [`is_checked`](Self::is_checked).
    #[must_use]
    #[track_caller]
    pub fn on_change<M: Clone + 'static>(self, message: M) -> Self {
        self.entry.set_message(message);
        self
    }

    /// Return `true` if the box is currently checked.
    pub fn is_checked(&self) -> bool {
        self.entry.hwnd().and_then(sys::control::check_state) == Some(true)
    }

    /// Check or uncheck the box without triggering [`on_change`](Self::on_change).
    pub fn set_checked(&self, checked: bool) {
        if let Some(hwnd) = self.entry.hwnd() {
            sys::control::set_check_state(hwnd, Some(checked));
        }
    }
}

super::common!(CheckBox);

impl<Msg: Clone + 'static> Ui<Msg> {
    /// Create an unchecked box labelled `text`. Use [`CheckBox::set_checked`] to set the initial
    /// state.
    pub fn check_box(&self, text: &str) -> CheckBox {
        CheckBox {
            entry: self.create_control(
                text,
                Toggle {
                    style: WINDOW_STYLE(BS_AUTOCHECKBOX as u32) | WS_GROUP | WS_TABSTOP,
                    painter: Painter::CheckBox,
                },
            ),
        }
    }
}

pub(super) struct Toggle {
    pub(super) style: WINDOW_STYLE,
    pub(super) painter: Painter,
}

impl Control for Toggle {
    fn class(&self) -> Class {
        Class {
            name: "BUTTON",
            style: self.style,
            notification: Notification::Command(BN_CLICKED),
            painter: Some(self.painter),
            ..Class::default()
        }
    }

    fn size_hint(&self, entry: &Entry, font: &Font) -> SizeHint {
        let text = font.measure_text(&entry.text());
        SizeHint {
            size: Size {
                width: font.px(20) + text.width,
                height: text.height + font.px(2),
            },
            stretch: false,
        }
    }
}
