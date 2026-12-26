use std::cell::{Cell, RefCell};
use std::mem::replace;
use std::rc::Rc;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Controls::{
    LVS_NOCOLUMNHEADER, LVS_REPORT, LVS_SHOWSELALWAYS, LVS_SINGLESEL,
};
use windows::Win32::UI::WindowsAndMessaging::{
    WINDOW_STYLE, WS_EX_CLIENTEDGE, WS_GROUP, WS_TABSTOP,
};

use crate::control::{Class, Control, Entry, Notification};
use crate::layout::{Size, SizeHint};
use crate::state::Message;
use crate::sys;
use crate::sys::font::Font;
use crate::window::Ui;

/// A list with a check box per item. Any number of items can be checked, but only one can be
/// selected at a time.
#[derive(Clone)]
pub struct CheckList<T> {
    entry: Rc<Entry<ListView<T>>>,
}

impl<T: Clone + PartialEq + 'static> CheckList<T> {
    /// When the user checks or unchecks an item, call `message` with its value and new checked
    /// state. Pass the result to [`App::handle_message`](crate::App::handle_message).
    #[must_use]
    #[track_caller]
    pub fn on_toggle<M: 'static>(self, message: impl Fn(T, bool) -> M + 'static) -> Self {
        self.entry.assert_message_type::<M>();
        let message = move |value, checked| Box::new(message(value, checked)) as Message;
        self.entry
            .control
            .on_toggle
            .replace(Some(Box::new(message)));
        self
    }

    /// When the user selects a different item, call `message` with its value and pass the result to
    /// [`App::handle_message`](crate::App::handle_message). Clearing the selection sends no
    /// message.
    #[must_use]
    #[track_caller]
    pub fn on_select<M: 'static>(self, message: impl Fn(T) -> M + 'static) -> Self {
        self.entry.assert_message_type::<M>();
        let message = move |value| Box::new(message(value)) as Message;
        self.entry
            .control
            .on_select
            .replace(Some(Box::new(message)));
        self
    }

    /// Set the number of visible rows. The default is eight. Additional rows scroll.
    #[must_use]
    pub fn visible_rows(self, rows: u16) -> Self {
        self.entry.control.visible_rows.set(rows);
        self
    }

    /// Replace the list with `(value, label, checked)` entries. This clears the selection and sends
    /// no selection or toggle messages.
    pub fn set_items<L: AsRef<str>>(&self, items: impl IntoIterator<Item = (T, L, bool)>) {
        let control = &self.entry.control;
        let items = items.into_iter().map(|(value, text, checked)| ListItem {
            value,
            text: text.as_ref().to_owned(),
            checked,
        });
        control.items.replace(items.collect());
        control.selected.set(None);
        let Some(hwnd) = self.entry.hwnd() else {
            return;
        };
        self.entry.without_notifications(|| {
            sys::list::clear(hwnd);
            for (index, item) in control.items.borrow().iter().enumerate() {
                sys::list::insert(hwnd, index, &item.text);
                sys::list::set_checked(hwnd, index, item.checked);
            }
        });
        sys::list::fit_column(hwnd);
    }

    /// Check or uncheck the first item matching `value` without sending a toggle message. Return
    /// `false` if no item matches.
    pub fn set_checked(&self, value: &T, checked: bool) -> bool {
        let mut items = self.entry.control.items.borrow_mut();
        let Some(index) = items.iter().position(|item| item.value == *value) else {
            return false;
        };
        items[index].checked = checked;
        if let Some(hwnd) = self.entry.hwnd() {
            self.entry
                .without_notifications(|| sys::list::set_checked(hwnd, index, checked));
        }
        true
    }

    /// Return the values of all checked items in list order, regardless of selection.
    pub fn checked_values(&self) -> Vec<T> {
        let items = self.entry.control.items.borrow();
        items
            .iter()
            .filter(|item| item.checked)
            .map(|item| item.value.clone())
            .collect()
    }
}

super::common!(CheckList<T>);

impl<Msg: Clone + 'static> Ui<Msg> {
    /// Create an empty check list. Populate it with [`CheckList::set_items`].
    pub fn check_list<T: Clone + PartialEq + 'static>(&self) -> CheckList<T> {
        let list = ListView {
            visible_rows: Cell::new(8),
            items: RefCell::new(Vec::new()),
            selected: Cell::new(None),
            on_toggle: RefCell::new(None),
            on_select: RefCell::new(None),
        };
        let entry = self.create_control("", list);
        if let Some(hwnd) = entry.hwnd() {
            sys::list::init(hwnd);
        }
        CheckList { entry }
    }
}

struct ListView<T> {
    visible_rows: Cell<u16>,
    // Compare against this snapshot when processing WM_NOTIFY.
    items: RefCell<Vec<ListItem<T>>>,
    selected: Cell<Option<usize>>,
    on_toggle: RefCell<Option<ToggleFn<T>>>,
    on_select: RefCell<Option<SelectFn<T>>>,
}

struct ListItem<T> {
    value: T,
    text: String,
    checked: bool,
}

type ToggleFn<T> = Box<dyn Fn(T, bool) -> Message>;
type SelectFn<T> = Box<dyn Fn(T) -> Message>;

impl<T: Clone + 'static> ListView<T> {
    fn value(&self, index: usize) -> T {
        self.items.borrow()[index].value.clone()
    }

    fn toggle_message(&self, index: usize, checked: bool) -> Option<Message> {
        let on_toggle = self.on_toggle.borrow();
        Some(on_toggle.as_ref()?(self.value(index), checked))
    }

    fn selection_message(&self, index: usize) -> Option<Message> {
        let on_select = self.on_select.borrow();
        Some(on_select.as_ref()?(self.value(index)))
    }
}

impl<T: Clone + 'static> Control for ListView<T> {
    fn class(&self) -> Class {
        let list = LVS_REPORT | LVS_NOCOLUMNHEADER | LVS_SINGLESEL | LVS_SHOWSELALWAYS;
        Class {
            name: "SysListView32",
            style: WINDOW_STYLE(list) | WS_GROUP | WS_TABSTOP,
            ex_style: WS_EX_CLIENTEDGE,
            notification: Notification::Notify,
            ..Class::default()
        }
    }

    fn size_hint(&self, _: &Entry, font: &Font) -> SizeHint {
        SizeHint {
            size: Size {
                width: 30 * font.char_width(),
                height: super::list_height(i32::from(self.visible_rows.get()), font),
            },
            stretch: true,
        }
    }

    fn on_notification(&self, entry: &Entry) -> Option<Message> {
        let list = entry.hwnd()?;
        let nr_items = self.items.borrow().len();
        for index in 0..nr_items {
            let checked = sys::list::is_checked(list, index);
            let was_checked = replace(&mut self.items.borrow_mut()[index].checked, checked);
            if checked != was_checked
                && let Some(message) = self.toggle_message(index, checked)
            {
                return Some(message);
            }
        }
        let selected = sys::list::selected(list);
        if selected == self.selected.replace(selected) {
            return None;
        }
        self.selection_message(selected?)
    }

    fn item_labels(&self) -> Vec<String> {
        let items = self.items.borrow();
        items.iter().map(|item| item.text.clone()).collect()
    }

    // List views only update scroll bars while visible.
    fn on_show(&self, hwnd: HWND) {
        sys::list::fit_column(hwnd);
    }

    fn set_dark(&self, hwnd: HWND, dark: bool) {
        sys::list::set_colours(hwnd, dark);
    }
}

#[cfg(all(test, feature = "testing"))]
mod tests {
    use super::CheckList;
    use crate::testing::Harness;
    use crate::{App, LayoutNode, Sidebar, Window, sys};

    struct Fixes {
        pages: Sidebar,
        list: CheckList<usize>,
    }

    impl App for Fixes {
        type Message = ();

        fn layout(&self) -> LayoutNode {
            let first = LayoutNode::from("Nothing to see here");
            self.pages.with_pages([first, LayoutNode::from(&self.list)])
        }

        fn handle_message(&mut self, (): (), _: &Window<()>) {}
    }

    #[test]
    fn hidden_list_recalculates_column_width() {
        let harness = Harness::start(Window::builder("Fixes"), |ui| Fixes {
            pages: ui.sidebar(["First", "Fixes"]),
            list: ui.check_list().visible_rows(4),
        });
        let Fixes { pages, list } = harness.app();
        list.set_items((0..20).map(|fix| (fix, "A line far too long to fit ".repeat(5), true)));
        pages.select_page(1);
        assert!(!sys::list::has_horizontal_scrollbar(
            list.entry.hwnd().unwrap()
        ));
    }
}
