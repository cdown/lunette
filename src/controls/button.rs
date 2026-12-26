use std::cell::Cell;
use std::rc::Rc;

use windows::Win32::UI::WindowsAndMessaging::{
    BN_CLICKED, BS_PUSHBUTTON, WINDOW_STYLE, WS_GROUP, WS_TABSTOP,
};

use crate::control::{Class, Control, Entry, Notification};
use crate::layout::{Size, SizeHint};
use crate::sys;
use crate::sys::font::Font;
use crate::sys::paint::Painter;
use crate::window::Ui;

/// A push button. You can bind [Enter](Self::activate_on_enter) or
/// [Escape](Self::activate_on_escape) to it.
#[derive(Clone)]
pub struct Button {
    entry: Rc<Entry<PushButton>>,
}

impl Button {
    /// Send `message` to [`App::handle_message`](crate::App::handle_message) when the user
    /// activates the button with the mouse or keyboard.
    #[must_use]
    #[track_caller]
    pub fn on_click<M: Clone + 'static>(self, message: M) -> Self {
        self.entry.set_message(message);
        self
    }

    /// Make Enter activate this button when enabled. If another push button has focus, Enter
    /// activates that button instead.
    #[must_use]
    pub fn activate_on_enter(self) -> Self {
        self.entry.control.default.set(true);
        if let Some(hwnd) = self.entry.hwnd() {
            sys::control::set_default_style(hwnd);
        }
        self
    }

    /// Make Escape activate this button. Without a cancel button, Escape requests a [window
    /// close](crate::Window::request_close). A disabled cancel button ignores Escape.
    #[must_use]
    pub fn activate_on_escape(self) -> Self {
        self.entry.control.cancel.set(true);
        self
    }

    /// Replace the button label. This doesn't resize the button, so use the longest label when
    /// creating it.
    pub fn set_text(&self, text: &str) {
        self.entry.set_text(text);
    }

    /// Return the current label, including any `&` mnemonic markers.
    pub fn text(&self) -> String {
        self.entry.text()
    }
}

super::common!(Button);

impl<Msg: Clone + 'static> Ui<Msg> {
    /// Create a push button labelled `text`. Prefix a letter with `&` to assign an Alt shortcut,
    /// eg. `"&Save"` for Alt+S. Use `&&` for a literal ampersand.
    pub fn button(&self, text: &str) -> Button {
        Button {
            entry: self.create_control(text, PushButton::default()),
        }
    }
}

#[derive(Default)]
struct PushButton {
    default: Cell<bool>,
    cancel: Cell<bool>,
}

impl Control for PushButton {
    fn class(&self) -> Class {
        Class {
            name: "BUTTON",
            style: WINDOW_STYLE(BS_PUSHBUTTON as u32) | WS_GROUP | WS_TABSTOP,
            notification: Notification::Command(BN_CLICKED),
            painter: Some(Painter::PushButton),
            ..Class::default()
        }
    }

    // Windows recommends a minimum of 75 x 23 DIPs.
    fn size_hint(&self, entry: &Entry, font: &Font) -> SizeHint {
        let text = font.measure_text(&entry.text());
        SizeHint {
            size: Size {
                width: (text.width + font.px(16)).max(font.px(75)),
                height: (text.height + font.px(8)).max(font.px(23)),
            },
            stretch: false,
        }
    }

    fn is_default(&self) -> bool {
        self.default.get()
    }

    fn is_cancel(&self) -> bool {
        self.cancel.get()
    }
}
