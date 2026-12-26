use super::{Container, Kind, LayoutContext, LayoutNode, Rect, sum_with_spacing};
use crate::state::WindowState;

impl LayoutNode {
    #[doc(hidden)]
    pub fn column(nodes: impl IntoIterator<Item = LayoutNode>) -> Self {
        Self::container(Column(nonempty_nodes(nodes)))
    }

    #[doc(hidden)]
    pub fn row(nodes: impl IntoIterator<Item = LayoutNode>) -> Self {
        Self::container(Row {
            nodes: nonempty_nodes(nodes),
            spacing_dip: None,
        })
    }

    pub(crate) fn row_with_spacing(
        nodes: impl IntoIterator<Item = LayoutNode>,
        spacing_dip: i32,
    ) -> Self {
        Self::container(Row {
            nodes: nonempty_nodes(nodes),
            spacing_dip: Some(spacing_dip),
        })
    }
}

fn nonempty_nodes(nodes: impl IntoIterator<Item = LayoutNode>) -> Vec<LayoutNode> {
    nodes
        .into_iter()
        .filter(|node| !matches!(node.0, Kind::Empty))
        .collect()
}

struct Column(Vec<LayoutNode>);

impl Container for Column {
    fn width(&self, ctx: &LayoutContext) -> i32 {
        let widths = self.0.iter().map(|node| node.width(ctx));
        widths.max().unwrap_or(0)
    }

    fn height(&self, ctx: &LayoutContext, width: i32) -> i32 {
        let heights = self.0.iter().map(|node| node.cell_height(ctx, width));
        sum_with_spacing(heights, ctx.spacing())
    }

    fn arrange(&self, rect: Rect, ctx: &LayoutContext, place: &mut dyn FnMut(usize, Rect)) {
        let mut cell = rect;
        for node in &self.0 {
            cell.height = node.cell_height(ctx, rect.width);
            node.arrange_in_cell(cell, ctx, place);
            cell.y += cell.height + ctx.spacing();
        }
    }

    fn install(&mut self, window: &WindowState, order: &mut Vec<usize>) {
        for node in &mut self.0 {
            node.install(window, order);
        }
    }
}

struct Row {
    nodes: Vec<LayoutNode>,
    spacing_dip: Option<i32>,
}

impl Row {
    fn spacing(&self, ctx: &LayoutContext) -> i32 {
        match self.spacing_dip {
            Some(spacing_dip) => ctx.font.px(spacing_dip),
            None => ctx.spacing(),
        }
    }

    fn nr_spacers(&self) -> usize {
        self.nodes.iter().filter(|node| node.is_spacer()).count()
    }
}

impl Container for Row {
    fn width(&self, ctx: &LayoutContext) -> i32 {
        let nodes = self.nodes.iter().filter(|node| !node.is_spacer());
        sum_with_spacing(nodes.map(|node| node.width(ctx)), self.spacing(ctx))
    }

    fn height(&self, ctx: &LayoutContext, _: i32) -> i32 {
        let heights = self
            .nodes
            .iter()
            .map(|node| node.height(ctx, node.width(ctx)));
        heights.max().unwrap_or(0)
    }

    fn arrange(&self, rect: Rect, ctx: &LayoutContext, place: &mut dyn FnMut(usize, Rect)) {
        let remaining_width = rect.width - self.width(ctx);
        let spacer_width = remaining_width / self.nr_spacers().max(1) as i32;
        let mut cell = rect;
        for node in &self.nodes {
            if node.is_spacer() {
                cell.x += spacer_width;
                continue;
            }
            cell.width = node.width(ctx);
            node.arrange_in_cell(cell, ctx, place);
            cell.x += cell.width + self.spacing(ctx);
        }
    }

    fn install(&mut self, window: &WindowState, order: &mut Vec<usize>) {
        for node in &mut self.nodes {
            node.install(window, order);
        }
    }
}

impl LayoutNode {
    fn is_spacer(&self) -> bool {
        matches!(self.0, Kind::Spacer)
    }
}
