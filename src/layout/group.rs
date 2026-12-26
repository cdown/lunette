use windows::Win32::UI::WindowsAndMessaging::{BS_GROUPBOX, WINDOW_STYLE, WS_GROUP};

use super::{Container, LayoutContext, LayoutNode, Rect, SizeHint};
use crate::control::{Class, Control, Entry};
use crate::place::create_control;
use crate::state::WindowState;
use crate::sys::font::Font;
use crate::sys::paint::Painter;

/// Draw a frame around `node` with `title` at the top. A mnemonic in the title focuses the first
/// control in the group. To disable the group as a whole, wrap it in a [`Panel`](crate::Panel).
pub fn group(title: impl Into<String>, node: impl Into<LayoutNode>) -> LayoutNode {
    LayoutNode::container(Group {
        title: title.into(),
        frame: None,
        node: node.into(),
    })
}

struct Group {
    title: String,
    frame: Option<usize>,
    node: LayoutNode,
}

struct Frame;

impl Control for Frame {
    fn class(&self) -> Class {
        Class {
            name: "BUTTON",
            style: WINDOW_STYLE(BS_GROUPBOX as u32) | WS_GROUP,
            painter: Some(Painter::Group),
            ..Class::default()
        }
    }

    fn size_hint(&self, _: &Entry, _: &Font) -> SizeHint {
        SizeHint::default()
    }
}

fn padding(ctx: &LayoutContext) -> i32 {
    ctx.font.px(9)
}

fn title_height(ctx: &LayoutContext) -> i32 {
    ctx.font.line_height() + ctx.font.px(4)
}

impl Container for Group {
    fn width(&self, ctx: &LayoutContext) -> i32 {
        let title = ctx.font.measure_text(&self.title).width;
        self.node.width(ctx).max(title) + 2 * padding(ctx)
    }

    fn height(&self, ctx: &LayoutContext, width: i32) -> i32 {
        let inside = width - 2 * padding(ctx);
        title_height(ctx) + self.node.cell_height(ctx, inside) + padding(ctx)
    }

    fn arrange(&self, rect: Rect, ctx: &LayoutContext, place: &mut dyn FnMut(usize, Rect)) {
        if let Some(frame) = self.frame {
            place(frame, rect);
        }
        let inside = Rect {
            x: rect.x + padding(ctx),
            y: rect.y + title_height(ctx),
            width: rect.width - 2 * padding(ctx),
            height: rect.height - title_height(ctx) - padding(ctx),
        };
        self.node.arrange_in_cell(inside, ctx, place);
    }

    fn install(&mut self, window: &WindowState, order: &mut Vec<usize>) {
        let frame = create_control(window, &self.title, None, Frame).index;
        self.frame = Some(frame);
        order.push(frame);
        self.node.install(window, order);
    }
}
