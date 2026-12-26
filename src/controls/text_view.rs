use std::cell::Cell;
use std::rc::Rc;

use windows::Win32::UI::WindowsAndMessaging::{
    ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE, ES_READONLY, WINDOW_STYLE, WS_EX_CLIENTEDGE,
    WS_GROUP, WS_HSCROLL, WS_TABSTOP, WS_VSCROLL,
};

use crate::control::{Class, Control, Entry};
use crate::layout::{Size, SizeHint};
use crate::sys;
use crate::sys::font::Font;
use crate::window::Ui;

/// A read-only, scrollable text field, eg. for displaying a log. Users can select and copy text.
#[derive(Clone)]
pub struct TextView {
    entry: Rc<Entry<ReadOnlyEdit>>,
}

impl TextView {
    /// Reserve space for `lines` visible lines at layout time. The default is ten.
    #[must_use]
    pub fn height_in_lines(self, lines: u16) -> Self {
        self.entry.control.lines.set(lines);
        self
    }

    /// Use a fixed width of roughly `chars` characters, based on average character width. By
    /// default the view fills its column.
    #[must_use]
    pub fn width_in_chars(self, chars: u16) -> Self {
        self.entry.control.chars.set(Some(chars));
        self
    }

    /// Set the text and scroll to the top. Accepts both `\n` and `\r\n`.
    pub fn set_text(&self, text: &str) {
        if let Some(hwnd) = self.entry.hwnd() {
            // Multiline EDIT controls require CRLF.
            let text = text.replace("\r\n", "\n").replace('\n', "\r\n");
            sys::control::set_text(hwnd, &text);
        }
    }

    /// Select all the text and copy it to the clipboard, including lines outside the visible area.
    pub fn copy_all(&self) {
        if let Some(hwnd) = self.entry.hwnd() {
            sys::control::copy_all(hwnd);
        }
    }
}

super::common!(TextView);

impl<Msg: Clone + 'static> Ui<Msg> {
    /// Create an empty read-only text view. Use [`TextView::set_text`] to fill it.
    pub fn text_view(&self) -> TextView {
        let edit = ReadOnlyEdit {
            lines: Cell::new(10),
            chars: Cell::new(None),
        };
        let entry = self.create_control("", edit);
        if let Some(hwnd) = entry.hwnd() {
            // Remove the default 32,767 character limit.
            sys::control::limit_text(hwnd, 0);
        }
        TextView { entry }
    }
}

struct ReadOnlyEdit {
    lines: Cell<u16>,
    chars: Cell<Option<u16>>,
}

impl Control for ReadOnlyEdit {
    fn class(&self) -> Class {
        let edit = ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL | ES_AUTOHSCROLL;
        Class {
            name: "EDIT",
            style: WINDOW_STYLE(edit as u32) | WS_VSCROLL | WS_HSCROLL | WS_GROUP | WS_TABSTOP,
            ex_style: WS_EX_CLIENTEDGE,
            ..Class::default()
        }
    }

    fn size_hint(&self, _: &Entry, font: &Font) -> SizeHint {
        let chars = i32::from(self.chars.get().unwrap_or(40));
        let scroll_bar = font.px(17);
        SizeHint {
            size: Size {
                width: chars * font.char_width() + font.px(10) + scroll_bar,
                height: i32::from(self.lines.get()) * font.line_height() + font.px(8) + scroll_bar,
            },
            stretch: self.chars.get().is_none(),
        }
    }
}
