use std::cell::RefCell;
use std::rc::Rc;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    CBN_SELCHANGE, CBS_DROPDOWNLIST, WINDOW_STYLE, WS_GROUP, WS_TABSTOP, WS_VSCROLL,
};

use crate::control::{Class, Control, Entry, Notification};
use crate::layout::{Size, SizeHint};
use crate::sys;
use crate::sys::control::COMBO_BOX;
use crate::sys::font::Font;
use crate::window::Ui;

/// A drop-down list of labelled values. The user selects a label and [`value`](Self::value) returns
/// the corresponding `T`.
#[derive(Clone)]
pub struct ComboBox<T> {
    entry: Rc<Entry<Dropdown<T>>>,
}

impl<T: Clone + PartialEq + 'static> ComboBox<T> {
    /// Send `message` to [`App::handle_message`](crate::App::handle_message) when the user changes
    /// the selection. Calling [`select`](Self::select) directly doesn't send it.
    #[must_use]
    #[track_caller]
    pub fn on_change<M: Clone + 'static>(self, message: M) -> Self {
        self.entry.set_message(message);
        self
    }

    /// Set the minimum number of items to show when the list opens.
    #[must_use]
    pub fn min_visible_items(self, items: u16) -> Self {
        if let Some(hwnd) = self.entry.hwnd() {
            sys::control::set_combo_min_visible(hwnd, items);
        }
        self
    }

    /// Replace the list with `(value, label)` pairs. Keep the selected value even if its label or
    /// position changes. Clear the selection if the value is missing.
    pub fn set_items<L: AsRef<str>>(&self, items: impl IntoIterator<Item = (T, L)>) {
        let selected = self.value();
        let items = items.into_iter().map(|(value, text)| Item {
            value,
            text: text.as_ref().to_owned(),
        });
        self.entry.control.items.replace(items.collect());
        if let Some(hwnd) = self.entry.hwnd() {
            COMBO_BOX.replace_items(hwnd, &self.entry.control.item_labels());
        }
        if let Some(selected) = selected {
            self.select(&selected);
        }
    }

    /// Select the first item matching `value`. Return `false` and leave the selection unchanged if
    /// no item matches.
    pub fn select(&self, value: &T) -> bool {
        let items = self.entry.control.items.borrow();
        let index = items.iter().position(|item| item.value == *value);
        if let (Some(index), Some(hwnd)) = (index, self.entry.hwnd()) {
            COMBO_BOX.select(hwnd, index);
        }
        index.is_some()
    }

    /// Return the selected value, or `None` if no item is selected.
    pub fn value(&self) -> Option<T> {
        let index = COMBO_BOX.selected(self.entry.hwnd()?)?;
        let items = self.entry.control.items.borrow();
        items.get(index).map(|item| item.value.clone())
    }
}

super::common!(ComboBox<T>);

impl<Msg: Clone + 'static> Ui<Msg> {
    /// Create an empty combo box. Call [`ComboBox::set_items`] during initialisation so the layout
    /// allows for the widest label.
    pub fn combo_box<T: Clone + PartialEq + 'static>(&self) -> ComboBox<T> {
        let items = RefCell::new(Vec::new());
        ComboBox {
            entry: self.create_control("", Dropdown { items }),
        }
    }
}

struct Dropdown<T> {
    items: RefCell<Vec<Item<T>>>,
}

struct Item<T> {
    value: T,
    text: String,
}

impl<T: 'static> Control for Dropdown<T> {
    fn class(&self) -> Class {
        Class {
            name: "COMBOBOX",
            style: WINDOW_STYLE(CBS_DROPDOWNLIST as u32) | WS_VSCROLL | WS_GROUP | WS_TABSTOP,
            notification: Notification::Command(CBN_SELCHANGE),
            dark_theme: "DarkMode_CFD",
            ..Class::default()
        }
    }

    fn size_hint(&self, _: &Entry, font: &Font) -> SizeHint {
        SizeHint {
            size: Size {
                // Allow for padding and the drop-down arrow.
                width: super::max_item_width(&self.item_labels(), font) + font.px(36),
                height: font.line_height() + font.px(8),
            },
            stretch: true,
        }
    }

    fn item_labels(&self) -> Vec<String> {
        let items = self.items.borrow();
        items.iter().map(|item| item.text.clone()).collect()
    }

    // The drop-down has its own HWND. Theme it separately for a dark scroll bar.
    fn set_dark(&self, hwnd: HWND, dark: bool) {
        if let Some(list) = sys::control::combo_list_hwnd(hwnd) {
            sys::theme::set_control_theme(list, dark.then_some("DarkMode_Explorer"));
        }
    }
}
