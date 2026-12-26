use std::cell::Cell;
use std::rc::Rc;

use windows::Win32::System::SystemServices::SS_LEFT;
use windows::Win32::UI::WindowsAndMessaging::{WINDOW_STYLE, WS_GROUP};

use crate::control::{Class, Control, Entry};
use crate::layout::{Size, SizeHint};
use crate::sys::font::Font;
use crate::sys::paint::Painter;
use crate::window::Ui;

/// A label whose text the application can change, eg. a status line.
#[derive(Clone)]
pub struct Label {
    entry: Rc<Entry<Text>>,
}

impl Label {
    /// Reserve `lines` lines at layout time and wrap the text to the column width. By default the
    /// label is sized for its initial text on one line.
    #[must_use]
    pub fn height_in_lines(self, lines: u16) -> Self {
        self.entry.control.lines.set(Some(lines));
        self
    }

    /// Replace the displayed text without resizing the label. Use
    /// [`height_in_lines`](Self::height_in_lines) during initialisation if later text might need
    /// more space.
    pub fn set_text(&self, text: &str) {
        self.entry.set_text(text);
    }

    /// Return the current label text, including any `&` mnemonic markers.
    pub fn text(&self) -> String {
        self.entry.text()
    }
}

super::common!(Label);

impl<Msg: Clone + 'static> Ui<Msg> {
    /// Create a label whose text you can change later. For a fixed label, pass a `&str` directly to
    /// the layout.
    pub fn label(&self, text: &str) -> Label {
        Label {
            entry: self.create_control(text, Text::default()),
        }
    }
}

#[derive(Default)]
pub(crate) struct Text {
    lines: Cell<Option<u16>>,
}

impl Control for Text {
    fn class(&self) -> Class {
        Class {
            name: "STATIC",
            style: WINDOW_STYLE(SS_LEFT.0) | WS_GROUP,
            painter: Some(Painter::Label),
            ..Class::default()
        }
    }

    fn size_hint(&self, entry: &Entry, font: &Font) -> SizeHint {
        match self.lines.get() {
            None => SizeHint {
                size: font.measure_text(&entry.text()),
                stretch: false,
            },
            Some(lines) => SizeHint {
                size: Size {
                    width: 0,
                    height: i32::from(lines) * font.line_height(),
                },
                stretch: true,
            },
        }
    }
}
