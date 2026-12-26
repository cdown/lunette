use std::any::TypeId;
use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{WINDOW_EX_STYLE, WINDOW_STYLE};

use crate::layout::SizeHint;
use crate::state::{Message, MessageFn, message_fn};
use crate::sys;
use crate::sys::font::Font;
use crate::sys::paint::Painter;

pub(crate) struct Entry<C: ?Sized = dyn Control> {
    pub(crate) index: usize,
    pub(crate) class: Class,
    // Cleared on destruction since Windows can reuse the handle.
    hwnd: Cell<Option<HWND>>,
    text: RefCell<String>,
    // Internal controls have no application message type.
    message_type: Option<TypeId>,
    message: RefCell<Option<MessageFn>>,
    pub(crate) suppress_notifications: Cell<bool>,
    pub(crate) control: C,
}

pub(crate) const FIRST_ID: u16 = 100;

pub(crate) trait Control: 'static {
    fn class(&self) -> Class;

    fn size_hint(&self, entry: &Entry, font: &Font) -> SizeHint;

    fn on_notification(&self, entry: &Entry) -> Option<Message> {
        entry.make_message()
    }

    fn item_labels(&self) -> Vec<String> {
        Vec::new()
    }

    fn is_default(&self) -> bool {
        false
    }

    fn is_cancel(&self) -> bool {
        false
    }

    fn on_step(&self, _spinner: HWND, _up: bool) {}
    fn on_show(&self, _hwnd: HWND) {}
    fn set_dark(&self, _hwnd: HWND, _dark: bool) {}
}

pub(crate) struct Class {
    pub(crate) name: &'static str,
    pub(crate) style: WINDOW_STYLE,
    pub(crate) ex_style: WINDOW_EX_STYLE,
    pub(crate) notification: Notification,
    pub(crate) dark_theme: &'static str,
    pub(crate) painter: Option<Painter>,
}

impl Default for Class {
    fn default() -> Self {
        Self {
            name: "",
            style: WINDOW_STYLE(0),
            ex_style: WINDOW_EX_STYLE(0),
            notification: Notification::None,
            dark_theme: "DarkMode_Explorer",
            painter: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Notification {
    None,
    Command(u32),
    // WM_NOTIFY can come from another process. Query the control instead of dereferencing lParam.
    Notify,
}

impl<C: Control> Entry<C> {
    pub(crate) fn new(index: usize, text: &str, message_type: Option<TypeId>, control: C) -> Self {
        Self {
            index,
            class: control.class(),
            hwnd: Cell::new(None),
            text: RefCell::new(text.to_owned()),
            message_type,
            message: RefCell::new(None),
            suppress_notifications: Cell::new(false),
            control,
        }
    }
}

impl Entry {
    pub(crate) fn set_visible(&self, visible: bool) {
        if let Some(hwnd) = self.hwnd() {
            sys::control::set_visible(hwnd, visible);
            if visible {
                self.control.on_show(hwnd);
            }
        }
    }
}

impl<C: ?Sized> Entry<C> {
    pub(crate) fn id(&self) -> u16 {
        FIRST_ID + self.index as u16
    }

    #[track_caller]
    pub(crate) fn set_message<M: Clone + 'static>(&self, message: M) {
        self.assert_message_type::<M>();
        self.message.replace(Some(message_fn(message)));
    }

    #[track_caller]
    pub(crate) fn assert_message_type<M: 'static>(&self) {
        assert!(
            self.message_type == Some(TypeId::of::<M>()),
            "control message type does not match App::Message"
        );
    }

    fn make_message(&self) -> Option<Message> {
        self.message.borrow().as_ref().map(|f| f())
    }

    pub(crate) fn without_notifications(&self, change: impl FnOnce()) {
        self.suppress_notifications.set(true);
        change();
        self.suppress_notifications.set(false);
    }

    pub(crate) fn set_enabled(&self, enabled: bool) {
        if let Some(hwnd) = self.hwnd() {
            sys::control::set_enabled(hwnd, enabled);
        }
    }

    pub(crate) fn is_enabled(&self) -> bool {
        self.hwnd().is_some_and(sys::control::is_enabled)
    }

    pub(crate) fn hwnd(&self) -> Option<HWND> {
        self.hwnd.get()
    }

    pub(crate) fn set_hwnd(&self, hwnd: Option<HWND>) {
        self.hwnd.set(hwnd);
    }

    pub(crate) fn text(&self) -> String {
        self.text.borrow().clone()
    }

    pub(crate) fn set_text(&self, text: &str) {
        text.clone_into(&mut self.text.borrow_mut());
        if let Some(hwnd) = self.hwnd() {
            sys::control::set_text(hwnd, text);
        }
    }
}
