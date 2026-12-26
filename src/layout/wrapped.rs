use super::{Container, LayoutContext, LayoutNode, Rect};
use crate::controls::Text;
use crate::place::create_control;
use crate::state::WindowState;

/// Wrap static text at the column width. The text contributes to the height only, so include
/// another node in the column to set its width.
pub fn wrapped_text(text: impl Into<String>) -> LayoutNode {
    LayoutNode::container(WrappedText {
        text: text.into(),
        label: None,
    })
}

struct WrappedText {
    text: String,
    label: Option<usize>,
}

impl Container for WrappedText {
    fn width(&self, _: &LayoutContext) -> i32 {
        0
    }

    fn height(&self, ctx: &LayoutContext, width: i32) -> i32 {
        ctx.font.measure_wrapped_text(&self.text, width).height
    }

    fn arrange(&self, rect: Rect, _: &LayoutContext, place: &mut dyn FnMut(usize, Rect)) {
        if let Some(label) = self.label {
            place(label, rect);
        }
    }

    fn install(&mut self, window: &WindowState, order: &mut Vec<usize>) {
        let label = create_control(window, &self.text, None, Text::default()).index;
        self.label = Some(label);
        order.push(label);
    }
}
