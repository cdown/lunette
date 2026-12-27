use std::collections::HashMap;

use windows::Win32::Foundation::HWND;

use super::{NamedControl, is_frame, is_label};
use crate::layout::{Rect, Size};
use crate::sys;
use crate::sys::font::Font;
use crate::sys::inspect;

struct VisibleControl<'a> {
    control: &'a NamedControl,
    rect: Rect,
}

pub(super) fn layout_errors(window: HWND, controls: &[NamedControl], dpi: u32) -> Vec<String> {
    let visible: Vec<VisibleControl> = controls
        .iter()
        .filter_map(|control| {
            let hwnd = control.entry.hwnd()?;
            sys::window::is_visible(hwnd).then(|| VisibleControl {
                control,
                rect: inspect::child_rect(hwnd),
            })
        })
        .collect();
    let mut problems = out_of_bounds(&visible, inspect::client_size(window));
    problems.extend(overlaps(&visible));
    problems.extend(clipped_labels(&visible, &Font::message_box(dpi)));
    problems.extend(duplicate_mnemonics(&visible));
    let layout_order: Vec<HWND> = controls
        .iter()
        .filter_map(|control| control.entry.hwnd())
        .collect();
    let mut tab_order = inspect::children(window);
    tab_order.retain(|child| layout_order.contains(child));
    if tab_order != layout_order {
        problems.push("tab order differs from layout order".to_owned());
    }
    problems
}

fn out_of_bounds(controls: &[VisibleControl], window: Size) -> Vec<String> {
    let is_outside = |rect: Rect| {
        rect.x < 0
            || rect.y < 0
            || rect.x + rect.width > window.width
            || rect.y + rect.height > window.height
    };
    controls
        .iter()
        .filter(|visible| is_outside(visible.rect))
        .map(|visible| {
            let Rect {
                x,
                y,
                width,
                height,
            } = visible.rect;
            format!(
                "{} at ({x}, {y}) with size {width}x{height} extends outside the {}x{} window",
                visible.control, window.width, window.height
            )
        })
        .collect()
}

fn overlaps(controls: &[VisibleControl]) -> Vec<String> {
    let overlap = |one: Rect, other: Rect| {
        one.x < other.x + other.width
            && other.x < one.x + one.width
            && one.y < other.y + other.height
            && other.y < one.y + one.height
    };
    let mut problems = Vec::new();
    let mut previous: Vec<&VisibleControl> = Vec::new();
    for visible in controls
        .iter()
        .filter(|visible| !is_frame(&visible.control.entry))
    {
        for other in &previous {
            if overlap(visible.rect, other.rect) {
                problems.push(format!("{} overlaps {}", other.control, visible.control));
            }
        }
        previous.push(visible);
    }
    problems
}

fn clipped_labels(controls: &[VisibleControl], font: &Font) -> Vec<String> {
    controls
        .iter()
        .filter(|visible| is_label(&visible.control.entry))
        .filter_map(|visible| {
            let Rect { width, height, .. } = visible.rect;
            let needed = font.measure_wrapped_text(&visible.control.entry.text(), width);
            (needed.width > width || needed.height > height).then(|| {
                format!(
                    "{} is clipped (needs {}x{}, has {width}x{height})",
                    visible.control, needed.width, needed.height
                )
            })
        })
        .collect()
}

fn duplicate_mnemonics(controls: &[VisibleControl]) -> Vec<String> {
    let mut mnemonics: HashMap<char, &NamedControl> = HashMap::new();
    let mut problems = Vec::new();
    for VisibleControl { control, .. } in controls {
        if let Some(mnemonic) = control.mnemonic
            && let Some(other) = mnemonics.insert(mnemonic, control)
        {
            let mnemonic = mnemonic.to_ascii_uppercase();
            problems.push(format!(
                "duplicate mnemonic Alt+{mnemonic} on {other} and {control}"
            ));
        }
    }
    problems
}
