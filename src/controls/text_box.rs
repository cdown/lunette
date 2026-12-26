use std::rc::Rc;

use windows::Win32::UI::WindowsAndMessaging::{
    EN_CHANGE, ES_AUTOHSCROLL, WINDOW_STYLE, WS_EX_CLIENTEDGE, WS_GROUP, WS_TABSTOP,
};

use crate::control::{Class, Control, Entry, Notification};
use crate::layout::{Size, SizeHint};
use crate::sys;
use crate::sys::font::Font;
use crate::window::Ui;

/// A single-line text field that fills its column and scrolls horizontally as the user types.
#[derive(Clone)]
pub struct TextBox {
    entry: Rc<Entry<Edit>>,
}

impl TextBox {
    /// Send `message` to [`App::handle_message`](crate::App::handle_message) when the user edits
    /// the field. Read the current contents with [`text`](Self::text).
    #[must_use]
    #[track_caller]
    pub fn on_change<M: Clone + 'static>(self, message: M) -> Self {
        self.entry.set_message(message);
        self
    }

    /// Limit the amount of text the user can type or paste. This doesn't change the field width.
    #[must_use]
    pub fn max_length(self, chars: u32) -> Self {
        if let Some(hwnd) = self.entry.hwnd() {
            sys::control::limit_text(hwnd, chars);
        }
        self
    }

    /// Return the current contents of the field.
    pub fn text(&self) -> String {
        self.entry.hwnd().map(sys::window::text).unwrap_or_default()
    }
}

super::common!(TextBox);

impl<Msg: Clone + 'static> Ui<Msg> {
    /// Create an empty single-line text field.
    pub fn text_box(&self) -> TextBox {
        TextBox {
            entry: self.create_control("", Edit::default()),
        }
    }
}

#[derive(Default)]
pub(super) struct Edit {
    pub(super) style: i32,
    pub(super) chars: Option<i32>,
}

impl Control for Edit {
    fn class(&self) -> Class {
        Class {
            name: "EDIT",
            style: WINDOW_STYLE((ES_AUTOHSCROLL | self.style) as u32) | WS_GROUP | WS_TABSTOP,
            ex_style: WS_EX_CLIENTEDGE,
            notification: Notification::Command(EN_CHANGE),
            dark_theme: "DarkMode_CFD",
            ..Class::default()
        }
    }

    fn size_hint(&self, _: &Entry, font: &Font) -> SizeHint {
        SizeHint {
            size: Size {
                width: self.chars.unwrap_or(20) * font.char_width() + font.px(10),
                height: font.line_height() + font.px(8),
            },
            stretch: self.chars.is_none(),
        }
    }
}
