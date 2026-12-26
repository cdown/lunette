use std::any::TypeId;
use std::rc::Rc;

use windows::Win32::Foundation::HWND;

use crate::control::{Control, Entry};
use crate::layout::{LayoutContext, LayoutNode, Rect, Size, SizeHint};
use crate::state::WindowState;
use crate::sys;
use crate::sys::control::Placement;
use crate::sys::font::Font;

// Standard dialog margin in DIPs.
const MARGIN_DIP: i32 = 11;

pub(crate) fn create_control<C: Control>(
    state: &WindowState,
    text: &str,
    message_type: Option<TypeId>,
    control: C,
) -> Rc<Entry<C>> {
    let entry = Rc::new(Entry::new(
        state.controls().len(),
        text,
        message_type,
        control,
    ));
    state.add_control(entry.clone());
    create_hwnd(state, &*entry);
    entry
}

fn create_hwnd(state: &WindowState, entry: &Entry) {
    let Some(window) = state.hwnd() else {
        return;
    };
    let Ok(hwnd) = sys::control::create(window, &entry.class, &entry.text(), entry.id()) else {
        return;
    };
    state.with_font(|font| sys::control::set_font(hwnd, font));
    if entry.class.painter.is_some() {
        sys::paint::subclass(hwnd);
    }
    entry.set_hwnd(Some(hwnd));
}

pub(crate) fn install(state: &WindowState, mut node: LayoutNode) {
    let mut order = Vec::new();
    node.install(state, &mut order);
    // Tab and Alt mnemonics follow child window z-order. Controls may have been created in a
    // different order.
    let controls = state.controls();
    let handles: Vec<HWND> = order
        .iter()
        .filter_map(|&index| controls[index].hwnd())
        .collect();
    sys::control::set_tab_order(&handles);
    state.set_layout(node, order);
    update_layout(state);
}

pub(crate) fn rescale(state: &WindowState, dpi: u32) {
    let Some(hwnd) = state.hwnd() else {
        return;
    };
    let old_rect = sys::window::screen_rect(hwnd);
    let font = Font::message_box(dpi);
    for entry in state.controls() {
        if let Some(control) = entry.hwnd() {
            sys::control::set_font(control, &font);
        }
    }
    // Keep the old font alive until all controls have switched.
    state.set_font(font);
    state.update_icons();
    update_layout(state);
    sys::window::reposition(hwnd, old_rect, state.is_dragging());
}

pub(crate) fn refresh_font(state: &WindowState) {
    let dpi = state.dpi();
    let system_font = Font::message_box(dpi);
    if state.with_font(|font| font.same_as(&system_font)) == Some(false) {
        rescale(state, dpi);
    }
}

pub(crate) fn update_layout(state: &WindowState) {
    let Some(hwnd) = state.hwnd() else {
        return;
    };
    let dpi = state.dpi();
    let title = sys::window::title_width(hwnd, dpi);
    let controls = state.controls();
    // Resizing can re-enter the window procedure. Release the layout borrow first.
    let mut placements = Vec::new();
    let Some(client) = state.with_layout(|node, font| {
        let size_hints: Vec<SizeHint> = controls
            .iter()
            .map(|entry| entry.control.size_hint(entry, font))
            .collect();
        let ctx = LayoutContext {
            font,
            size_hints: &size_hints,
        };
        let margin = font.px(MARGIN_DIP);
        let size = node.size(&ctx);
        let bounds = Rect {
            x: margin,
            y: margin,
            width: size.width.max(title - 2 * margin),
            height: size.height,
        };
        node.arrange(bounds, &ctx, &mut |index, rect| {
            if let Some(hwnd) = controls[index].hwnd() {
                placements.push(Placement { hwnd, rect });
            }
        });
        Size {
            width: bounds.width + 2 * margin,
            height: bounds.height + 2 * margin,
        }
    }) else {
        return;
    };
    sys::window::resize_client(hwnd, client.width, client.height, dpi);
    // Moving onto another monitor can trigger a nested layout via WM_DPICHANGED.
    if state.dpi() != dpi {
        return;
    }
    sys::control::place(&placements);
    for entry in &controls {
        if let Some(hwnd) = entry.hwnd() {
            entry.control.on_show(hwnd);
        }
    }
}
