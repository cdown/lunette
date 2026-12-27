//! Test native windows with the `testing` feature enabled in `[dev-dependencies]`.
//!
//! [`Harness`] runs the message loop until idle after each simulated action.
//!
//! ```no_run
//! # use lunette::{App, Button, LayoutNode, Window, column};
//! # use lunette::testing::Harness;
//! #[derive(Clone, Debug, PartialEq)]
//! enum Msg {
//!     Greet,
//! }
//!
//! struct Greeter {
//!     greet: Button,
//!     greeted: bool,
//! }
//!
//! impl App for Greeter {
//!     type Message = Msg;
//!
//!     fn layout(&self) -> LayoutNode {
//!         column![&self.greet]
//!     }
//!
//!     fn handle_message(&mut self, _: Msg, _: &Window<Msg>) {
//!         self.greeted = true;
//!     }
//! }
//!
//! let mut harness = Harness::start(Window::builder("Greeter"), |ui| Greeter {
//!     greet: ui.button("Say &hello").on_click(Msg::Greet),
//!     greeted: false,
//! });
//! harness.click("Say hello");
//! assert!(harness.app().greeted);
//! ```

mod checks;
mod prompts;

use std::fmt;
use std::rc::Rc;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VIRTUAL_KEY, VK_DOWN, VK_ESCAPE, VK_RETURN, VK_RIGHT, VK_SPACE, VK_TAB, VK_UP,
};
use windows::Win32::UI::Shell::NIN_SELECT;

use crate::app::App;
use crate::control::Entry;
use crate::sys;
use crate::sys::inspect;
use crate::sys::paint::Painter;
use crate::window::{AppWindow, PumpResult, Ui, Window, WindowBuilder};

pub use prompts::PromptInfo;
pub(crate) use prompts::{answer, intercepting_prompts};

/// A key to send with [`Harness::press`] or [`Harness::press_shifted`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[expect(missing_docs, reason = "variants correspond to key names")]
pub enum Key {
    Enter,
    Escape,
    Tab,
    Space,
    Up,
    Down,
    Right,
}

impl Key {
    fn code(self) -> VIRTUAL_KEY {
        match self {
            Self::Enter => VK_RETURN,
            Self::Escape => VK_ESCAPE,
            Self::Tab => VK_TAB,
            Self::Space => VK_SPACE,
            Self::Up => VK_UP,
            Self::Down => VK_DOWN,
            Self::Right => VK_RIGHT,
        }
    }
}

/// A window under test on a private desktop. Each simulated action runs the message loop until
/// idle, so you can check the result straight away.
///
/// Use the control's caption without mnemonic markers or trailing colons, eg. `"Name"` for
/// `"&Name:"`. Controls without captions inherit the preceding label or check box text. The first
/// matching control in layout order wins.
///
/// Looking up a missing control panics. You can query a disabled or hidden control, but trying to
/// interact with it panics.
pub struct Harness<A: App> {
    running: AppWindow<A>,
}

impl<A: App> Harness<A> {
    /// Create the window and call `init` as [`WindowBuilder::run`] would. Process the initial
    /// messages and [`check the layout`](Self::assert_layout) before returning.
    ///
    /// # Panics
    ///
    /// Panics if desktop setup or window creation fails, or if the layout is invalid.
    #[track_caller]
    pub fn start(
        builder: WindowBuilder<A::Message>,
        init: impl FnOnce(&Ui<A::Message>) -> A,
    ) -> Self {
        sys::desktop::use_test_desktop()
            .unwrap_or_else(|err| panic!("failed to switch to the test desktop ({err})"));
        prompts::start();
        // A new thread can inherit a held Shift key, reversing tab order.
        inspect::hold_shift(false);
        let running = AppWindow::start(builder, init)
            .unwrap_or_else(|err| panic!("failed to create the test window ({err})"));
        let mut harness = Self { running };
        harness.run_until_idle();
        harness.assert_layout();
        harness
    }

    /// Process pending messages until the queue is empty. Call this after posting a message
    /// yourself with [`Window::post_message`]. Simulated actions already do this.
    ///
    /// # Panics
    ///
    /// Propagates application panics and panics on message loop errors.
    #[track_caller]
    pub fn run_until_idle(&mut self) {
        loop {
            match self.running.pump_once(false) {
                Ok(PumpResult::Dispatched) => {}
                Ok(PumpResult::Idle | PumpResult::Quit) => return,
                Err(err) => panic!("failed to process window messages ({err})"),
            }
        }
    }

    /// Borrow the application to check its state after an action.
    pub fn app(&self) -> &A {
        self.running.app()
    }

    /// Borrow the window under test, eg. to [post a message](Window::post_message) directly.
    pub fn window(&self) -> &Window<A::Message> {
        self.running.window()
    }

    /// Return the messages delivered to [`App::handle_message`] since [`start`](Self::start), in
    /// delivery order.
    pub fn messages(&self) -> &[A::Message] {
        self.running.messages()
    }

    /// Destroy the window if it is still open and return the application. To test a
    /// [`WindowBuilder::on_close_request`] handler, call [`Window::request_close`] and then
    /// [`run_until_idle`](Self::run_until_idle) first.
    pub fn close(self) -> A {
        self.running.into_app()
    }

    /// Call `answer` whenever the application shows a prompt or message box. Return the exact
    /// button label to click, or `None` to cancel. The test panics if a prompt has no handler or
    /// the label doesn't match a button.
    pub fn answer_prompts(&mut self, answer: impl FnMut(&PromptInfo) -> Option<String> + 'static) {
        prompts::answer_with(answer);
    }

    /// Return the prompts and message boxes the application has shown, in display order.
    pub fn prompts(&self) -> Vec<PromptInfo> {
        prompts::history()
    }

    /// Click the named button, check box or radio button and process any messages it sends.
    #[track_caller]
    pub fn click(&mut self, name: &str) {
        let button = self.find_interactive(name, |entry| {
            entry.class.name == "BUTTON" && !is_frame(entry)
        });
        inspect::click(hwnd(&button));
        self.run_until_idle();
    }

    /// Select `item` by its label in a combo box or sidebar. Use `"Pages"` as the name of a
    /// sidebar.
    #[track_caller]
    pub fn select_option(&mut self, name: &str, item: &str) {
        let list = self.find_interactive(name, has_items);
        let index = item_index(&list, item);
        if list.class.name == "LISTBOX" {
            inspect::choose_from_list_box(hwnd(&list), index);
        } else {
            inspect::choose_from_combo_box(hwnd(&list), index);
        }
        self.run_until_idle();
    }

    /// Focus the check list and select the item by label without changing its check mark.
    #[track_caller]
    pub fn select_list_item(&mut self, name: &str, item: &str) {
        let list = self.find_interactive(name, has_items);
        inspect::set_focus(hwnd(&list));
        sys::list::select(hwnd(&list), item_index(&list, item));
        self.run_until_idle();
    }

    /// Select the check list item by label, then press Space to toggle its check mark. Any
    /// selection change is handled before the toggle.
    #[track_caller]
    pub fn toggle_list_item(&mut self, name: &str, item: &str) {
        self.select_list_item(name, item);
        self.press(Key::Space);
    }

    /// Focus the named text or number field and type at the caret. This respects the field's input
    /// limit and replaces any selected text.
    #[track_caller]
    pub fn type_text(&mut self, name: &str, text: &str) {
        let edit = self.find_interactive(name, |entry| entry.class.name == "EDIT");
        inspect::set_focus(hwnd(&edit));
        for unit in text.encode_utf16() {
            inspect::type_character(hwnd(&edit), unit);
        }
        self.run_until_idle();
    }

    /// Send a key to the focused control, or to the window if no control has focus.
    #[track_caller]
    pub fn press(&mut self, key: Key) {
        inspect::press_key(self.keyboard_target(), key.code());
        self.run_until_idle();
    }

    /// Hold Shift while sending `key`, eg. to move backwards through the tab order with
    /// [`Key::Tab`].
    #[track_caller]
    pub fn press_shifted(&mut self, key: Key) {
        inspect::hold_shift(true);
        self.press(key);
        inspect::hold_shift(false);
    }

    /// Simulate Alt plus `letter` to activate a mnemonic, eg. `'s'` for `"&Save"`.
    #[track_caller]
    pub fn press_alt(&mut self, letter: char) {
        inspect::press_alt(self.keyboard_target(), letter);
        self.run_until_idle();
    }

    /// Simulate clicking the window's minimise button, including any [`WindowBuilder::on_minimise`]
    /// handler.
    #[track_caller]
    pub fn minimise(&mut self) {
        inspect::press_minimise(self.hwnd());
        self.run_until_idle();
    }

    /// Simulate a click on the window's tray icon and process the resulting messages. Panics if the
    /// window has no tray icon.
    #[track_caller]
    pub fn click_tray_icon(&mut self) {
        self.tray_menu_labels();
        inspect::tray_event(self.hwnd(), NIN_SELECT);
        self.run_until_idle();
    }

    /// Open the tray menu and choose `item` by label, ignoring mnemonic markers.
    ///
    /// # Panics
    ///
    /// Panics if the window has no tray icon or the item does not exist.
    #[track_caller]
    pub fn select_tray_item(&mut self, item: &str) {
        let index = label_index(&self.tray_menu_labels(), item);
        inspect::select_tray_item(self.hwnd(), index);
        self.run_until_idle();
    }

    /// Simulate moving the window to a monitor with the given DPI and [`check the new
    /// layout`](Self::assert_layout).
    #[track_caller]
    pub fn set_dpi(&mut self, dpi: u32) {
        inspect::set_dpi(self.hwnd(), dpi);
        self.run_until_idle();
        self.assert_layout();
    }

    /// Return whether the named control is enabled, even if it is hidden.
    #[track_caller]
    pub fn is_enabled(&self, name: &str) -> bool {
        self.find_control(name, |entry| !is_label(entry))
            .is_enabled()
    }

    /// Return whether the named control has keyboard focus.
    #[track_caller]
    pub fn has_focus(&self, name: &str) -> bool {
        inspect::focused_window() == self.find_control(name, |entry| !is_label(entry)).hwnd()
    }

    /// Return whether the named check box or radio button is checked. An indeterminate check box
    /// counts as unchecked.
    #[track_caller]
    pub fn is_checked(&self, name: &str) -> bool {
        let button = self.find_control(name, |entry| entry.class.name == "BUTTON");
        sys::control::check_state(hwnd(&button)) == Some(true)
    }

    /// Check the visible controls and tab order. [`start`](Self::start) and
    /// [`set_dpi`](Self::set_dpi) do this automatically. Call it yourself after switching pages.
    ///
    /// # Panics
    ///
    /// Panics on clipped labels, overlapping or out-of-bounds controls, duplicate mnemonics or a
    /// tab order that differs from the layout.
    #[track_caller]
    pub fn assert_layout(&self) {
        let Some(window) = self.window().hwnd() else {
            return;
        };
        // set_dpi changes the layout without moving the window to another monitor.
        let dpi = self.window().state().dpi();
        let problems = checks::layout_errors(window, &self.controls(), dpi);
        assert!(
            problems.is_empty(),
            "invalid window layout at {dpi} DPI\n{}",
            problems.join("\n")
        );
    }

    fn controls(&self) -> Vec<NamedControl> {
        let state = self.window().state();
        let entries = state.controls();
        let mut controls: Vec<NamedControl> = Vec::new();
        for index in state.layout_order() {
            let control = NamedControl::new(&entries[index], controls.last());
            controls.push(control);
        }
        controls
    }

    #[track_caller]
    fn find_control(&self, name: &str, matches: impl Fn(&Entry) -> bool) -> Rc<Entry> {
        let controls = self.controls();
        let found = controls
            .iter()
            .find(|control| control.name == name && matches(&control.entry));
        let Some(found) = found else {
            let names: Vec<&str> = controls.iter().map(|other| other.name.as_str()).collect();
            panic!("no matching control {name:?} in {names:?}");
        };
        Rc::clone(&found.entry)
    }

    #[track_caller]
    fn find_interactive(&self, name: &str, matches: impl Fn(&Entry) -> bool) -> Rc<Entry> {
        let entry = self.find_control(name, matches);
        assert!(entry.is_enabled(), "{name:?} is disabled");
        assert!(sys::window::is_visible(hwnd(&entry)), "{name:?} is hidden");
        entry
    }

    #[track_caller]
    fn tray_menu_labels(&self) -> Vec<String> {
        let items = self.window().state().tray_menu_labels();
        items.expect("the window has no tray icon")
    }

    #[track_caller]
    fn hwnd(&self) -> HWND {
        self.window().hwnd().expect("the window has closed")
    }

    #[track_caller]
    fn keyboard_target(&self) -> HWND {
        inspect::focused_window().unwrap_or_else(|| self.hwnd())
    }
}

struct NamedControl {
    name: String,
    mnemonic: Option<char>,
    entry: Rc<Entry>,
}

impl NamedControl {
    fn new(entry: &Rc<Entry>, previous: Option<&NamedControl>) -> Self {
        let text = entry.text();
        let mut name = String::new();
        let mut mnemonic = None;
        let mut characters = text.chars();
        while let Some(character) = characters.next() {
            if character != '&' {
                name.push(character);
            } else if let Some(next) = characters.next() {
                name.push(next);
                if next != '&' {
                    mnemonic = Some(next.to_ascii_lowercase());
                }
            }
        }
        let name = match previous {
            Some(previous) if text.is_empty() && is_field_label(&previous.entry) => {
                previous.name.clone()
            }
            _ => name.trim_end_matches(':').to_owned(),
        };
        Self {
            name,
            mnemonic,
            entry: Rc::clone(entry),
        }
    }
}

impl fmt::Display for NamedControl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.name.is_empty() {
            f.write_str("<unnamed control>")
        } else {
            write!(f, "{:?}", self.name)
        }
    }
}

fn is_label(entry: &Entry) -> bool {
    entry.class.painter == Some(Painter::Label)
}

fn is_field_label(entry: &Entry) -> bool {
    is_label(entry) || entry.class.painter == Some(Painter::CheckBox)
}

fn is_frame(entry: &Entry) -> bool {
    entry.class.painter == Some(Painter::Group)
}

fn has_items(entry: &Entry) -> bool {
    !entry.control.item_labels().is_empty()
}

#[track_caller]
fn hwnd(entry: &Entry) -> HWND {
    entry.hwnd().expect("the window has closed")
}

#[track_caller]
fn item_index(list: &Entry, item: &str) -> usize {
    label_index(&list.control.item_labels(), item)
}

#[track_caller]
fn label_index(items: &[String], wanted: &str) -> usize {
    items
        .iter()
        .position(|item| item.replace('&', "") == wanted.replace('&', ""))
        .unwrap_or_else(|| panic!("item {wanted:?} missing from {items:?}"))
}
