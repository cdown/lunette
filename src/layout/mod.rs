mod form;
mod grid;
mod group;
mod panel;
mod sidebar;
mod stack;
#[cfg(test)]
mod tests;
mod wrapped;

pub use form::{Form, LabelColumn};
pub use grid::grid;
pub use group::group;
pub use panel::Panel;
pub use sidebar::Sidebar;
pub use wrapped::wrapped_text;

use crate::controls::Text;
use crate::place::create_control;
use crate::state::WindowState;
use crate::sys::font::Font;

/// A control, label or container in a window layout. Return the root node from
/// [`App::layout`](crate::App::layout).
///
/// Pass controls by reference to [`column!`](crate::column!) or [`row!`](crate::row!) so the
/// application can still access them in [`App::handle_message`](crate::App::handle_message). The
/// order of controls in the layout determines the tab order.
#[must_use]
pub struct LayoutNode(Kind);

enum Kind {
    Empty,
    Control(usize),
    Label(String),
    Spacer,
    Container(Box<dyn Container>),
}

trait Container {
    fn width(&self, ctx: &LayoutContext) -> i32;

    fn height(&self, ctx: &LayoutContext, width: i32) -> i32;

    fn arrange(&self, rect: Rect, ctx: &LayoutContext, place: &mut dyn FnMut(usize, Rect));

    // Create implicit controls and collect control indices in tab order.
    fn install(&mut self, window: &WindowState, order: &mut Vec<usize>);
}

impl<T: Into<LayoutNode>> From<Option<T>> for LayoutNode {
    fn from(node: Option<T>) -> Self {
        node.map_or(Self(Kind::Empty), Into::into)
    }
}

/// Create a static label. Prefix a letter with `&` to focus the next control with Alt and that
/// letter. Use `&&` for a literal ampersand.
impl From<&str> for LayoutNode {
    fn from(text: &str) -> Self {
        Self(Kind::Label(text.to_owned()))
    }
}

impl From<String> for LayoutNode {
    fn from(text: String) -> Self {
        Self(Kind::Label(text))
    }
}

/// Stack nodes from top to bottom. The widest node determines the minimum column width.
/// Lists and text fields expand to fill the column. A `None` entry takes up no space.
///
/// ```
/// # use lunette::{column, row, spacer};
/// # use lunette::{Button, LayoutNode};
/// # fn layout(ok: &Button, cancel: &Button) -> LayoutNode {
/// column!["Save changes?", row![spacer(), ok, cancel]]
/// # }
/// ```
#[macro_export]
macro_rules! column {
    ($($node:expr),* $(,)?) => {
        $crate::LayoutNode::column([$($crate::LayoutNode::from($node)),*])
    };
}

/// Arrange nodes from left to right, centred vertically. Each node uses its preferred width. Use
/// `row![spacer(), ok, cancel]` to right-align the buttons. Omit a node and its spacing by passing
/// `None`.
#[macro_export]
macro_rules! row {
    ($($node:expr),* $(,)?) => {
        $crate::LayoutNode::row([$($crate::LayoutNode::from($node)),*])
    };
}

/// Divide the remaining width of a [`row!`] equally between its spacers.
/// For example, `row![spacer(), &button, spacer()]` centres the button.
pub fn spacer() -> LayoutNode {
    LayoutNode(Kind::Spacer)
}

// Client coordinates in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Rect {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) width: i32,
    pub(crate) height: i32,
}

impl Rect {
    fn inset_left(self, width: i32) -> Self {
        Self {
            x: self.x + width,
            width: self.width - width,
            ..self
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Size {
    pub(crate) width: i32,
    pub(crate) height: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SizeHint {
    pub(crate) size: Size,
    pub(crate) stretch: bool,
}

pub(crate) struct LayoutContext<'a> {
    pub(crate) font: &'a Font,
    pub(crate) size_hints: &'a [SizeHint],
}

impl LayoutContext<'_> {
    // Standard spacing between related controls in a Windows dialog.
    fn spacing(&self) -> i32 {
        self.font.px(7)
    }
}

fn sum_with_spacing(lengths: impl Iterator<Item = i32>, spacing: i32) -> i32 {
    lengths
        .reduce(|total, length| total + spacing + length)
        .unwrap_or(0)
}

impl LayoutNode {
    pub(crate) fn control(index: usize) -> Self {
        Self(Kind::Control(index))
    }

    fn container(container: impl Container + 'static) -> Self {
        Self(Kind::Container(Box::new(container)))
    }

    pub(crate) fn size(&self, ctx: &LayoutContext) -> Size {
        let width = self.width(ctx);
        Size {
            width,
            height: self.height(ctx, width),
        }
    }

    fn width(&self, ctx: &LayoutContext) -> i32 {
        match &self.0 {
            Kind::Empty | Kind::Label(_) | Kind::Spacer => 0,
            Kind::Control(index) => ctx.size_hints[*index].size.width,
            Kind::Container(container) => container.width(ctx),
        }
    }

    fn height(&self, ctx: &LayoutContext, width: i32) -> i32 {
        match &self.0 {
            Kind::Empty | Kind::Label(_) | Kind::Spacer => 0,
            Kind::Control(index) => ctx.size_hints[*index].size.height,
            Kind::Container(container) => container.height(ctx, width),
        }
    }

    fn cell_width(&self, ctx: &LayoutContext, column: i32) -> i32 {
        let stretch = match &self.0 {
            Kind::Empty | Kind::Label(_) | Kind::Spacer => false,
            Kind::Control(index) => ctx.size_hints[*index].stretch,
            Kind::Container(_) => true,
        };
        if stretch {
            column
        } else {
            self.width(ctx).min(column)
        }
    }

    fn cell_height(&self, ctx: &LayoutContext, column: i32) -> i32 {
        self.height(ctx, self.cell_width(ctx, column))
    }

    pub(crate) fn arrange(
        &self,
        rect: Rect,
        ctx: &LayoutContext,
        place: &mut dyn FnMut(usize, Rect),
    ) {
        match &self.0 {
            Kind::Empty | Kind::Label(_) | Kind::Spacer => {}
            Kind::Control(index) => place(*index, rect),
            Kind::Container(container) => container.arrange(rect, ctx, place),
        }
    }

    fn arrange_in_cell(&self, cell: Rect, ctx: &LayoutContext, place: &mut dyn FnMut(usize, Rect)) {
        let width = self.cell_width(ctx, cell.width);
        let height = self.height(ctx, width);
        let rect = Rect {
            x: cell.x,
            y: cell.y + (cell.height - height) / 2,
            width,
            height,
        };
        self.arrange(rect, ctx, place);
    }

    pub(crate) fn install(&mut self, window: &WindowState, order: &mut Vec<usize>) {
        if let Kind::Label(text) = &self.0 {
            self.0 = Kind::Control(create_control(window, text, None, Text::default()).index);
        }
        match &mut self.0 {
            Kind::Empty | Kind::Label(_) | Kind::Spacer => {}
            Kind::Control(index) => order.push(*index),
            Kind::Container(container) => container.install(window, order),
        }
    }
}
