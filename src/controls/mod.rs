mod button;
mod check_box;
mod check_list;
mod combo_box;
mod label;
mod number_box;
mod radio_group;
mod text_box;
mod text_view;
mod tri_state_check_box;

pub use button::Button;
pub use check_box::CheckBox;
pub use check_list::CheckList;
pub use combo_box::ComboBox;
pub use label::Label;
pub(crate) use label::Text;
pub use number_box::{NumberBox, NumberBoxValue};
pub use radio_group::RadioGroup;
pub use text_box::TextBox;
pub use text_view::TextView;
pub use tri_state_check_box::TriStateCheckBox;

use crate::sys::font::Font;

macro_rules! in_layout {
    ($control:ident $(<$value:ident>)?, $node:expr) => {
        impl$(<$value>)? From<&$control$(<$value>)?> for $crate::layout::LayoutNode {
            fn from(control: &$control$(<$value>)?) -> Self {
                $node(control)
            }
        }

        impl$(<$value>)? From<&Option<$control$(<$value>)?>> for $crate::layout::LayoutNode {
            fn from(control: &Option<$control$(<$value>)?>) -> Self {
                control.as_ref().map(Self::from).into()
            }
        }
    };
}

macro_rules! common {
    ($control:ident $(<$value:ident>)?) => {
        $crate::controls::in_layout!($control$(<$value>)?, |control: &$control$(<$value>)?| {
            $crate::layout::LayoutNode::control(control.entry.index)
        });

        impl$(<$value>)? $control$(<$value>)? {
            /// Enable or disable the control. Disabling a focused control moves focus to the next
            /// tab stop if there is one.
            pub fn set_enabled(&self, enabled: bool) {
                self.entry.set_enabled(enabled);
            }
        }
    };
}

use {common, in_layout};

pub(crate) fn max_item_width(items: &[String], font: &Font) -> i32 {
    items
        .iter()
        // List items treat & literally. DrawTextW interprets it as a mnemonic.
        .map(|item| font.measure_text(&item.replace('&', "&&")).width)
        .max()
        .unwrap_or(0)
}

pub(crate) fn list_height(lines: i32, font: &Font) -> i32 {
    lines * (font.line_height() + font.px(4)) + font.px(4)
}
