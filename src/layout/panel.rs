use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use super::{Container, LayoutContext, LayoutNode, Rect};
use crate::state::WindowState;
use crate::window::Ui;

/// A group of controls that can be enabled or disabled together. Create the panel with
/// [`Ui::panel`] and [wrap the controls](Self::wrap) in [`App::layout`](crate::App::layout).
#[derive(Clone)]
pub struct Panel(Rc<PanelState>);

struct PanelState {
    window: Weak<WindowState>,
    members: RefCell<Vec<usize>>,
    enabled: Cell<bool>,
    visible: Cell<bool>,
}

impl Panel {
    /// Wrap `node` in the panel and return the resulting layout node. The panel includes all
    /// controls in that subtree, including labels and group boxes.
    pub fn wrap(&self, node: impl Into<LayoutNode>) -> LayoutNode {
        LayoutNode::container(PanelNode {
            panel: Rc::clone(&self.0),
            node: node.into(),
        })
    }

    /// Enable or disable the panel's controls. You can call this during initialisation, before
    /// [`App::layout`](crate::App::layout) runs. For nested panels, the last call affecting a
    /// control takes precedence.
    pub fn set_enabled(&self, enabled: bool) {
        self.0.enabled.set(enabled);
        self.0.for_each_control(|entry| entry.set_enabled(enabled));
    }

    pub(crate) fn set_visible(&self, visible: bool) {
        self.0.visible.set(visible);
        self.0.for_each_control(|entry| entry.set_visible(visible));
    }
}

impl PanelState {
    fn for_each_control(&self, f: impl Fn(&crate::control::Entry)) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let controls = window.controls();
        let members = self.members.borrow().clone();
        for entry in members.into_iter().filter_map(|index| controls.get(index)) {
            f(entry);
        }
    }
}

struct PanelNode {
    panel: Rc<PanelState>,
    node: LayoutNode,
}

impl Container for PanelNode {
    fn width(&self, ctx: &LayoutContext) -> i32 {
        self.node.width(ctx)
    }

    fn height(&self, ctx: &LayoutContext, width: i32) -> i32 {
        self.node.cell_height(ctx, width)
    }

    fn arrange(&self, rect: Rect, ctx: &LayoutContext, place: &mut dyn FnMut(usize, Rect)) {
        self.node.arrange_in_cell(rect, ctx, place);
    }

    fn install(&mut self, window: &WindowState, order: &mut Vec<usize>) {
        let start = order.len();
        self.node.install(window, order);
        self.panel.members.replace(order[start..].to_vec());
        if !self.panel.enabled.get() {
            self.panel
                .for_each_control(|entry| entry.set_enabled(false));
        }
        if !self.panel.visible.get() {
            self.panel
                .for_each_control(|entry| entry.set_visible(false));
        }
    }
}

impl<Msg> Ui<Msg> {
    /// Create an enabled panel. Keep the handle in the application to change the panel's state from
    /// [`App::handle_message`](crate::App::handle_message).
    pub fn panel(&self) -> Panel {
        Panel(Rc::new(PanelState {
            window: Rc::downgrade(self.window().state_rc()),
            members: RefCell::new(Vec::new()),
            enabled: Cell::new(true),
            visible: Cell::new(true),
        }))
    }
}
