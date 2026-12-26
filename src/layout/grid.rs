use super::{Container, LayoutContext, LayoutNode, Rect, sum_with_spacing};
use crate::state::WindowState;

/// Arrange nodes in equal-width columns, filling each row from left to right. Each row is as tall
/// as its tallest node. `None` leaves an empty cell. A column count of zero is treated as one.
pub fn grid<N: Into<LayoutNode>>(columns: usize, nodes: impl IntoIterator<Item = N>) -> LayoutNode {
    LayoutNode::container(Grid {
        columns: columns.max(1),
        nodes: nodes.into_iter().map(Into::into).collect(),
    })
}

struct Grid {
    columns: usize,
    nodes: Vec<LayoutNode>,
}

impl Grid {
    fn gaps(&self, ctx: &LayoutContext) -> i32 {
        ctx.spacing() * (self.columns as i32 - 1)
    }

    fn column_width(&self, ctx: &LayoutContext, width: i32) -> i32 {
        (width - self.gaps(ctx)) / self.columns as i32
    }
}

fn row_height(row: &[LayoutNode], ctx: &LayoutContext, column: i32) -> i32 {
    let heights = row.iter().map(|node| node.cell_height(ctx, column));
    heights.max().unwrap_or(0)
}

impl Container for Grid {
    fn width(&self, ctx: &LayoutContext) -> i32 {
        let widths = self.nodes.iter().map(|node| node.width(ctx));
        widths.max().unwrap_or(0) * self.columns as i32 + self.gaps(ctx)
    }

    fn height(&self, ctx: &LayoutContext, width: i32) -> i32 {
        let column = self.column_width(ctx, width);
        let rows = self.nodes.chunks(self.columns);
        sum_with_spacing(rows.map(|row| row_height(row, ctx, column)), ctx.spacing())
    }

    fn arrange(&self, rect: Rect, ctx: &LayoutContext, place: &mut dyn FnMut(usize, Rect)) {
        let column = self.column_width(ctx, rect.width);
        let mut y = rect.y;
        for row in self.nodes.chunks(self.columns) {
            let mut cell = Rect {
                y,
                width: column,
                height: row_height(row, ctx, column),
                ..rect
            };
            for node in row {
                node.arrange_in_cell(cell, ctx, place);
                cell.x += column + ctx.spacing();
            }
            y += cell.height + ctx.spacing();
        }
    }

    fn install(&mut self, window: &WindowState, order: &mut Vec<usize>) {
        for node in &mut self.nodes {
            node.install(window, order);
        }
    }
}
