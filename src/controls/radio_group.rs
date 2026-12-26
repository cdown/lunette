use std::rc::Rc;

use windows::Win32::UI::WindowsAndMessaging::{
    BS_AUTORADIOBUTTON, WINDOW_STYLE, WS_GROUP, WS_TABSTOP,
};

use super::check_box::Toggle;
use crate::control::Entry;
use crate::layout::LayoutNode;
use crate::sys;
use crate::sys::paint::Painter;
use crate::window::Ui;

/// A row of radio buttons for choosing a single value. Tab focuses the group and the arrow keys
/// move between buttons.
#[derive(Clone)]
pub struct RadioGroup<T> {
    choices: Rc<[Choice<T>]>,
}

struct Choice<T> {
    value: T,
    button: Rc<Entry<Toggle>>,
}

const SPACING_DIP: i32 = 12;

impl<T: Clone + PartialEq + 'static> RadioGroup<T> {
    /// Send `message` to [`App::handle_message`](crate::App::handle_message) when the user selects
    /// a button. Read the selection with [`value`](Self::value).
    #[must_use]
    #[track_caller]
    pub fn on_change<M: Clone + 'static>(self, message: M) -> Self {
        for choice in self.choices.iter() {
            choice.button.set_message(message.clone());
        }
        self
    }

    /// Return the selected button's value, or `None` if no button is selected.
    pub fn value(&self) -> Option<T> {
        self.choices
            .iter()
            .find(|choice| choice.button.hwnd().and_then(sys::control::check_state) == Some(true))
            .map(|choice| choice.value.clone())
    }

    /// Select by value without triggering [`on_change`](Self::on_change). If no button matches,
    /// clear the selection and return `false`.
    pub fn select(&self, value: &T) -> bool {
        for choice in self.choices.iter() {
            if let Some(hwnd) = choice.button.hwnd() {
                sys::control::set_check_state(hwnd, Some(choice.value == *value));
            }
        }
        self.choices.iter().any(|choice| choice.value == *value)
    }
}

impl<T> RadioGroup<T> {
    /// Enable or disable all buttons in the group.
    pub fn set_enabled(&self, enabled: bool) {
        for choice in self.choices.iter() {
            choice.button.set_enabled(enabled);
        }
    }
}

super::in_layout!(RadioGroup<T>, |group: &RadioGroup<T>| {
    let buttons = group.choices.iter();
    LayoutNode::row_with_spacing(
        buttons.map(|choice| LayoutNode::control(choice.button.index)),
        SPACING_DIP,
    )
});

impl<Msg: Clone + 'static> Ui<Msg> {
    /// Create a radio button for each `(value, label)` pair. Use distinct values and call
    /// [`RadioGroup::select`] to set an initial selection. By default none is selected.
    pub fn radio_group<T, L: AsRef<str>>(
        &self,
        options: impl IntoIterator<Item = (T, L)>,
    ) -> RadioGroup<T> {
        let choices = options
            .into_iter()
            .enumerate()
            .map(|(index, (value, text))| {
                let mut style = WINDOW_STYLE(BS_AUTORADIOBUTTON as u32);
                if index == 0 {
                    style |= WS_GROUP | WS_TABSTOP;
                }
                let painter = Painter::RadioButton;
                let button = self.create_control(text.as_ref(), Toggle { style, painter });
                Choice { value, button }
            });
        RadioGroup {
            choices: choices.collect(),
        }
    }
}
