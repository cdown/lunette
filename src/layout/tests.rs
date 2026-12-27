use super::{
    Form, LabelColumn, LayoutContext, LayoutNode, Rect, Size, SizeHint, grid, group, spacer,
    wrapped_text,
};
use crate::control::{Class, Control, Entry};
use crate::place::create_control;
use crate::state::WindowState;
use crate::sys::font::Font;
use crate::{column, row};

struct Block(SizeHint);

impl Control for Block {
    fn class(&self) -> Class {
        Class::default()
    }

    fn size_hint(&self, _: &Entry, _: &Font) -> SizeHint {
        self.0
    }
}

struct TestLayout {
    window: WindowState,
    font: Font,
}

impl TestLayout {
    fn new() -> Self {
        Self {
            window: WindowState::default(),
            font: Font::message_box(96),
        }
    }

    fn block(&self, width: i32, height: i32) -> LayoutNode {
        self.add(width, height, false)
    }

    fn stretch_block(&self, width: i32, height: i32) -> LayoutNode {
        self.add(width, height, true)
    }

    fn add(&self, width: i32, height: i32, stretch: bool) -> LayoutNode {
        let size = Size { width, height };
        LayoutNode::control(
            create_control(&self.window, "", None, Block(SizeHint { size, stretch })).index,
        )
    }

    fn arrange(&self, mut node: LayoutNode, width: Option<i32>) -> Vec<Rect> {
        let mut order = Vec::new();
        node.install(&self.window, &mut order);
        let controls = self.window.controls();
        let size_hints: Vec<SizeHint> = controls
            .iter()
            .map(|entry| entry.control.size_hint(entry, &self.font))
            .collect();
        let ctx = LayoutContext {
            font: &self.font,
            size_hints: &size_hints,
        };
        let width = width.unwrap_or(node.width(&ctx));
        let height = node.height(&ctx, width);
        let mut rects = vec![Rect::default(); controls.len()];
        node.arrange(rect(0, 0, width, height), &ctx, &mut |index, rect| {
            rects[index] = rect;
        });
        order.into_iter().map(|index| rects[index]).collect()
    }
}

fn rect(x: i32, y: i32, width: i32, height: i32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

#[test]
fn column_stretches_only_expanding_controls() {
    let layout = TestLayout::new();
    let column = column![
        layout.block(80, 20),
        layout.stretch_block(50, 23),
        None::<LayoutNode>,
        layout.block(120, 17),
    ];
    assert_eq!(
        layout.arrange(column, Some(200)),
        [
            rect(0, 0, 80, 20),
            rect(0, 27, 200, 23),
            rect(0, 57, 120, 17),
        ]
    );
}

#[test]
fn row_centring_and_spacer() {
    let layout = TestLayout::new();
    let row = row![
        layout.stretch_block(40, 15),
        spacer(),
        layout.block(75, 23),
        layout.block(75, 23),
    ];
    assert_eq!(
        layout.arrange(row, Some(300)),
        [
            rect(0, 4, 40, 15),
            rect(143, 0, 75, 23),
            rect(225, 0, 75, 23),
        ]
    );
}

#[test]
fn shared_label_column() {
    let layout = TestLayout::new();
    let labels = LabelColumn::new();
    let page = column![
        Form::with_label_column(&labels)
            .field(layout.block(30, 15), layout.stretch_block(50, 23))
            .field("Left out with its field", None::<LayoutNode>)
            .full_width(layout.block(60, 13)),
        Form::with_label_column(&labels).field(layout.block(90, 15), layout.block(40, 15)),
    ];
    assert_eq!(
        layout.arrange(page, Some(300)),
        [
            rect(0, 4, 30, 15),
            rect(97, 0, 203, 23),
            rect(0, 30, 60, 13),
            rect(0, 50, 90, 15),
            rect(97, 50, 40, 15),
        ]
    );
}

#[test]
fn equal_grid_column_widths() {
    let layout = TestLayout::new();
    let grid = grid(
        2,
        [
            layout.block(80, 15),
            layout.block(50, 15),
            layout.stretch_block(60, 23),
        ],
    );
    assert_eq!(
        layout.arrange(grid, None),
        [rect(0, 0, 80, 15), rect(87, 0, 50, 15), rect(0, 22, 80, 23)]
    );
}

#[test]
fn group_padding_and_title() {
    let layout = TestLayout::new();
    let placed = layout.arrange(group("Display", layout.block(200, 20)), None);
    let [frame, inside] = placed[..] else {
        panic!("expected a group frame and its contents, got {placed:?}");
    };
    assert_eq!(frame.width, 218);
    assert_eq!(inside.x, 9);
    assert!(
        inside.y > layout.font.line_height(),
        "group contents at {inside:?} overlap the title"
    );
    assert_eq!(frame.height, inside.y + 20 + 9);
}

#[test]
fn wrapped_text_uses_column_width() {
    let layout = TestLayout::new();
    let text = "This is far too long to fit on one line of such a narrow column.";
    let placed = layout.arrange(column![layout.block(100, 20), wrapped_text(text)], None);
    assert_eq!(placed[1].width, 100);
    assert!(placed[1].height >= 3 * layout.font.line_height());
}
