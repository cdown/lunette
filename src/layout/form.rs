use std::cell::RefCell;
use std::rc::Rc;

use super::{Container, Kind, LayoutContext, LayoutNode, Rect, sum_with_spacing};
use crate::state::WindowState;

/// Arrange labelled fields in two columns. A text label can give its field an Alt shortcut,
/// eg. Alt+R for `"&Renderer:"`. A check box can also serve as the label.
///
/// ```
/// # use lunette::{ComboBox, Form, NumberBox, row};
/// # fn display(renderer: &ComboBox<String>, fov: &NumberBox<u32>) -> Form {
/// Form::new()
///     .field("&Renderer:", renderer)
///     .field("Field of &view:", row![fov, "degrees"])
///     .full_width("Changes apply when the game starts.")
/// # }
/// ```
#[must_use]
#[derive(Default)]
pub struct Form {
    rows: Vec<FormRow>,
    labels: LabelColumn,
}

struct FormRow {
    label: Option<LayoutNode>,
    node: LayoutNode,
}

/// A label column shared by several forms in the same window. Use it to align fields across groups
/// or pages.
#[derive(Clone, Default)]
pub struct LabelColumn {
    indices: Rc<RefCell<Vec<usize>>>,
}

impl LabelColumn {
    /// Create a column to pass to [`Form::with_label_column`] for each form that should share its
    /// width.
    pub fn new() -> Self {
        Self::default()
    }

    fn width(&self, ctx: &LayoutContext) -> i32 {
        let labels = self.indices.borrow();
        let widths = labels.iter().map(|&label| ctx.size_hints[label].size.width);
        widths.max().unwrap_or(0)
    }
}

impl Form {
    /// Create an empty form with its own label column.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a form sharing `labels`. The widest label in any of the forms determines where their
    /// fields start.
    pub fn with_label_column(labels: &LabelColumn) -> Self {
        Self {
            rows: Vec::new(),
            labels: labels.clone(),
        }
    }

    /// Append a row with `label` on the left and `field` on the right. Passing `None` for the field
    /// omits the entire row, including its label.
    pub fn field(self, label: impl Into<LayoutNode>, field: impl Into<LayoutNode>) -> Self {
        self.row(Some(label.into()), field.into())
    }

    /// Append a row spanning both columns, eg. a check box with its own label.
    pub fn full_width(self, node: impl Into<LayoutNode>) -> Self {
        self.row(None, node.into())
    }

    fn row(mut self, label: Option<LayoutNode>, node: LayoutNode) -> Self {
        if !matches!(node.0, Kind::Empty) {
            self.rows.push(FormRow { label, node });
        }
        self
    }

    fn field_offset(&self, ctx: &LayoutContext) -> i32 {
        self.labels.width(ctx) + ctx.spacing()
    }

    fn row_height(&self, row: &FormRow, ctx: &LayoutContext, width: i32) -> i32 {
        match &row.label {
            Some(label) => {
                let field = width - self.field_offset(ctx);
                label
                    .cell_height(ctx, width)
                    .max(row.node.cell_height(ctx, field))
            }
            None => row.node.cell_height(ctx, width),
        }
    }
}

impl From<Form> for LayoutNode {
    fn from(form: Form) -> Self {
        Self::container(form)
    }
}

impl Container for Form {
    fn width(&self, ctx: &LayoutContext) -> i32 {
        let widths = self.rows.iter().map(|row| {
            let field_offset = row.label.as_ref().map_or(0, |_| self.field_offset(ctx));
            field_offset + row.node.width(ctx)
        });
        widths.max().unwrap_or(0)
    }

    fn height(&self, ctx: &LayoutContext, width: i32) -> i32 {
        let rows = self.rows.iter();
        sum_with_spacing(
            rows.map(|row| self.row_height(row, ctx, width)),
            ctx.spacing(),
        )
    }

    fn arrange(&self, rect: Rect, ctx: &LayoutContext, place: &mut dyn FnMut(usize, Rect)) {
        let mut row_rect = rect;
        for row in &self.rows {
            row_rect.height = self.row_height(row, ctx, rect.width);
            if let Some(label) = &row.label {
                label.arrange_in_cell(row_rect, ctx, place);
                let field = row_rect.inset_left(self.field_offset(ctx));
                row.node.arrange_in_cell(field, ctx, place);
            } else {
                row.node.arrange_in_cell(row_rect, ctx, place);
            }
            row_rect.y += row_rect.height + ctx.spacing();
        }
    }

    fn install(&mut self, window: &WindowState, order: &mut Vec<usize>) {
        for row in &mut self.rows {
            if let Some(label) = &mut row.label {
                let start = order.len();
                label.install(window, order);
                self.labels.indices.borrow_mut().extend(&order[start..]);
            }
            row.node.install(window, order);
        }
    }
}
