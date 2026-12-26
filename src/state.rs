use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

use windows::Win32::Foundation::{HWND, LRESULT, WPARAM};
use windows::Win32::System::Power::HPOWERNOTIFY;
use windows::Win32::UI::WindowsAndMessaging::BN_CLICKED;
use windows::core::Owned;

use crate::control::{Entry, FIRST_ID, Notification};
use crate::icon::Icon;
use crate::instance::Instance;
use crate::layout::LayoutNode;
use crate::sys;
use crate::sys::font::Font;
use crate::sys::icon::IconPair;
use crate::theme::{Dark, Theme};
use crate::tray::TrayIcon;

#[derive(Default)]
pub(crate) struct WindowState {
    hwnd: Cell<Option<HWND>>,
    events: RefCell<VecDeque<Event>>,
    pub(crate) options: WindowOptions,
    destroy_pending: Cell<bool>,
    poisoned: Cell<bool>,
    font: RefCell<Option<Font>>,
    controls: RefCell<Vec<Rc<Entry>>>,
    layout: RefCell<Option<LayoutNode>>,
    layout_order: RefCell<Vec<usize>>,
    saved_focus: Cell<Option<HWND>>,
    dragging: Cell<bool>,
    // WM_SETICON leaves ownership with the caller.
    icons: RefCell<Option<IconPair>>,
    dark: RefCell<Option<Dark>>,
    power: RefCell<Option<Owned<HPOWERNOTIFY>>>,
    trim_pending: Cell<bool>,
}

#[derive(Default)]
pub(crate) struct WindowOptions {
    pub(crate) icon: Option<Icon>,
    pub(crate) theme: Theme,
    pub(crate) tray: Option<TrayIcon<MessageFn>>,
    pub(crate) instance: Option<SingleInstance>,
    pub(crate) trim_memory_when_hidden: bool,
    pub(crate) on_close_request: Option<MessageFn>,
    pub(crate) on_minimise: Option<MessageFn>,
    pub(crate) on_power_plan: Option<MessageFn>,
}

pub(crate) struct SingleInstance {
    pub(crate) instance: Instance,
    pub(crate) on_request: Box<dyn Fn(u32) -> Message>,
}

pub(crate) type Message = Box<dyn Any>;

pub(crate) type MessageFn = Box<dyn Fn() -> Message>;

pub(crate) fn message_fn<Msg: Clone + 'static>(message: Msg) -> MessageFn {
    Box::new(move || Box::new(message.clone()))
}

pub(crate) enum Event {
    Posted(Message),
    Control(usize),
    Close,
    Minimise,
    TrayClick,
    TrayItem(usize),
    PowerPlan,
    Request(u32),
}

impl WindowState {
    pub(crate) fn new(options: WindowOptions) -> Self {
        Self {
            options,
            ..Self::default()
        }
    }

    pub(crate) fn init_window(&self) {
        let Some(hwnd) = self.hwnd() else {
            return;
        };
        self.set_font(Font::message_box(sys::window::dpi(hwnd)));
        self.update_icons();
        if self.options.instance.is_some() {
            // Accept requests from unelevated instances even when running as administrator.
            sys::window::allow_message(hwnd, sys::instance::request_message());
        }
        if self.options.on_power_plan.is_some() {
            self.subscribe_power_plan();
        }
        self.add_tray_icon();
    }

    pub(crate) fn hwnd(&self) -> Option<HWND> {
        self.hwnd.get()
    }

    // Cross-thread SendMessage can queue an event without waking GetMessage.
    pub(crate) fn queue_event(&self, event: Event) {
        let first = {
            let mut events = self.events.borrow_mut();
            events.push_back(event);
            events.len() == 1
        };
        if first && let Some(hwnd) = self.hwnd() {
            sys::window::wake_message_loop(hwnd);
        }
    }

    pub(crate) fn next_event(&self) -> Option<Event> {
        self.events.borrow_mut().pop_front()
    }

    pub(crate) fn handle_event(&self, event: Event) -> Option<Message> {
        let invoke = |handler: &Option<MessageFn>| handler.as_ref().map(|f| f());
        match event {
            Event::Posted(message) => Some(message),
            Event::Control(index) => self.control_message(index),
            Event::Close if self.options.on_close_request.is_none() => {
                self.request_destroy();
                None
            }
            Event::Close => invoke(&self.options.on_close_request),
            Event::Minimise => invoke(&self.options.on_minimise),
            Event::PowerPlan => invoke(&self.options.on_power_plan),
            Event::TrayClick => invoke(&self.options.tray.as_ref()?.on_click),
            Event::TrayItem(index) => Some((self.options.tray.as_ref()?.items[index].message)()),
            Event::Request(code) => Some((self.options.instance.as_ref()?.on_request)(code)),
        }
    }

    pub(crate) fn request_destroy(&self) {
        self.destroy_pending.set(true);
    }

    pub(crate) fn is_destroy_pending(&self) -> bool {
        self.destroy_pending.get()
    }

    pub(crate) fn add_control(&self, entry: Rc<Entry>) {
        self.controls.borrow_mut().push(entry);
    }

    pub(crate) fn controls(&self) -> Vec<Rc<Entry>> {
        self.controls.borrow().clone()
    }

    pub(crate) fn handle_notification(&self, id: u16, notification: Notification) {
        let Some(entry) = self.control_by_id(id) else {
            return;
        };
        // BM_CLICK can generate notifications even for disabled buttons.
        if entry.class.notification != notification
            || entry.suppress_notifications.get()
            || !entry.is_enabled()
        {
            return;
        }
        // A single WM_NOTIFY is enough to drain all pending changes.
        if notification == Notification::Notify
            && self.has_pending_event(
                |event| matches!(event, Event::Control(index) if *index == entry.index),
            )
        {
            return;
        }
        self.queue_event(Event::Control(entry.index));
    }

    fn has_pending_event(&self, predicate: impl Fn(&Event) -> bool) -> bool {
        self.events.borrow().iter().any(predicate)
    }

    pub(crate) fn control_by_id(&self, id: u16) -> Option<Rc<Entry>> {
        let index = usize::from(id.checked_sub(FIRST_ID)?);
        self.controls.borrow().get(index).cloned()
    }

    pub(crate) fn default_button_id(&self) -> Option<u16> {
        let controls = self.controls.borrow();
        let default = controls
            .iter()
            .find(|entry| entry.control.is_default() && entry.is_enabled())?;
        Some(default.id())
    }

    pub(crate) fn handle_spin(&self, spinner: HWND, up: bool) {
        for entry in self.controls() {
            if entry.hwnd() == Some(spinner) && entry.is_enabled() {
                entry.control.on_step(spinner, up);
            }
        }
    }

    pub(crate) fn handle_escape(&self) {
        let controls = self.controls();
        match controls.iter().find(|entry| entry.control.is_cancel()) {
            Some(cancel) => {
                self.handle_notification(cancel.id(), Notification::Command(BN_CLICKED));
            }
            None => self.queue_event(Event::Close),
        }
    }

    fn control_message(&self, index: usize) -> Option<Message> {
        let entry = self.controls.borrow().get(index).cloned()?;
        let message = entry.control.on_notification(&entry);
        if message.is_some() && entry.class.notification == Notification::Notify {
            self.queue_event(Event::Control(index));
        }
        message
    }

    pub(crate) fn set_font(&self, font: Font) {
        self.font.replace(Some(font));
    }

    pub(crate) fn with_font<R>(&self, f: impl FnOnce(&Font) -> R) -> Option<R> {
        self.font.borrow().as_ref().map(f)
    }

    pub(crate) fn set_layout(&self, node: LayoutNode, layout_order: Vec<usize>) {
        self.layout.replace(Some(node));
        self.layout_order.replace(layout_order);
    }

    // Sending window messages here can re-enter the layout code with both borrows held.
    pub(crate) fn with_layout<R>(&self, f: impl FnOnce(&LayoutNode, &Font) -> R) -> Option<R> {
        let layout = self.layout.borrow();
        let font = self.font.borrow();
        Some(f(layout.as_ref()?, font.as_ref()?))
    }

    #[cfg(feature = "testing")]
    pub(crate) fn layout_order(&self) -> Vec<usize> {
        self.layout_order.borrow().clone()
    }

    fn load_icon_pair(&self) -> Option<IconPair> {
        self.options.icon.as_ref()?.load(self.dpi())
    }

    pub(crate) fn update_icons(&self) {
        let Some(hwnd) = self.hwnd() else {
            return;
        };
        if let Some(icons) = self.load_icon_pair() {
            sys::icon::set(hwnd, &icons);
            self.icons.replace(Some(icons));
        }
    }

    // Explorer loses tray icons on restart.
    pub(crate) fn add_tray_icon(&self) {
        let Some(hwnd) = self.hwnd() else {
            return;
        };
        let Some(tray) = &self.options.tray else {
            return;
        };
        sys::window::allow_message(hwnd, sys::tray::taskbar_created());
        let icons = self.load_icon_pair();
        sys::tray::add(
            hwnd,
            &tray.tooltip,
            icons.as_ref().map(|icons| *icons.small),
        );
    }

    pub(crate) fn handle_request(&self, code: u32) {
        if self.options.instance.is_some() {
            self.queue_event(Event::Request(code));
        }
    }

    pub(crate) fn schedule_trim(&self) {
        self.trim_pending.set(true);
    }

    // Trimming with messages pending would immediately fault pages back in.
    pub(crate) fn trim_if_idle(&self) {
        if self.options.trim_memory_when_hidden
            && self.trim_pending.get()
            && self
                .hwnd()
                .is_some_and(|hwnd| !sys::window::is_visible(hwnd))
            && sys::message::is_queue_empty()
        {
            self.trim_pending.set(false);
            sys::memory::trim();
        }
    }

    // The initial power notification can arrive after the first message. Queue one explicitly.
    pub(crate) fn subscribe_power_plan(&self) {
        self.power
            .replace(self.hwnd().and_then(sys::power::subscribe_plan_changes));
        self.queue_event(Event::PowerPlan);
    }

    pub(crate) fn on_power_plan_change(&self) {
        if self.power.borrow().is_some()
            && !self.has_pending_event(|event| matches!(event, Event::PowerPlan))
        {
            self.queue_event(Event::PowerPlan);
        }
    }

    pub(crate) fn tray_menu_labels(&self) -> Option<Vec<String>> {
        let items = &self.options.tray.as_ref()?.items;
        Some(items.iter().map(|item| item.label.clone()).collect())
    }

    pub(crate) fn show_tray_menu(&self, x: i32, y: i32) {
        let (Some(hwnd), Some(items)) = (self.hwnd(), self.tray_menu_labels()) else {
            return;
        };
        if !items.is_empty()
            && let Some(index) = sys::menu::popup(hwnd, &items, x, y, self.is_dark())
        {
            self.queue_event(Event::TrayItem(index));
        }
    }

    pub(crate) fn remove_tray_icon(&self) {
        if let Some(hwnd) = self.hwnd()
            && self.options.tray.is_some()
        {
            sys::tray::remove(hwnd);
        }
    }

    pub(crate) fn apply_theme(&self) {
        let Some(hwnd) = self.hwnd() else {
            return;
        };
        let dark = self.options.theme.is_dark();
        self.dark.replace(dark.then(Dark::new));
        sys::theme::set_dark_title_bar(hwnd, dark);
        for entry in self.controls() {
            if let Some(control) = entry.hwnd() {
                sys::theme::set_control_theme(control, dark.then_some(entry.class.dark_theme));
                entry.control.set_dark(control, dark);
            }
        }
        sys::theme::redraw(hwnd);
    }

    pub(crate) fn is_dark(&self) -> bool {
        self.dark.borrow().is_some()
    }

    pub(crate) fn erase_background(&self, dc: WPARAM) -> Option<LRESULT> {
        let dark = self.dark.borrow();
        let dark = dark.as_ref()?;
        sys::theme::erase_background(self.hwnd()?, dc, &dark.background);
        Some(LRESULT(1))
    }

    pub(crate) fn set_field_colours(&self, dc: WPARAM) -> Option<LRESULT> {
        let dark = self.dark.borrow();
        let dark = dark.as_ref()?;
        Some(sys::theme::set_dc_colours(
            dc,
            Dark::TEXT,
            Dark::FIELD,
            &dark.field,
        ))
    }

    pub(crate) fn set_control_colours(&self, dc: WPARAM) -> Option<LRESULT> {
        let dark = self.dark.borrow();
        let dark = dark.as_ref()?;
        Some(sys::theme::set_dc_colours(
            dc,
            Dark::TEXT,
            Dark::BACKGROUND,
            &dark.background,
        ))
    }

    pub(crate) fn set_dragging(&self, dragging: bool) {
        self.dragging.set(dragging);
    }

    pub(crate) fn is_dragging(&self) -> bool {
        self.dragging.get()
    }

    pub(crate) fn dpi(&self) -> u32 {
        self.with_font(Font::dpi).unwrap_or(96)
    }

    pub(crate) fn save_focus(&self, focus: Option<HWND>) {
        self.saved_focus.set(focus);
    }

    pub(crate) fn saved_focus(&self) -> Option<HWND> {
        self.saved_focus.get()
    }

    pub(crate) fn poison(&self) {
        self.poisoned.set(true);
    }

    pub(crate) fn is_poisoned(&self) -> bool {
        self.poisoned.get()
    }
}

thread_local! {
    static WINDOWS: RefCell<Vec<Rc<WindowState>>> = const { RefCell::new(Vec::new()) };
    static PENDING_WINDOW: RefCell<Option<Rc<WindowState>>> = const { RefCell::new(None) };
}

// CreateWindowExW calls the window procedure before returning the HWND. Associate the pending state
// with the handle on the first call.
pub(crate) fn lookup_or_register(hwnd: HWND) -> Option<Rc<WindowState>> {
    lookup(hwnd).or_else(|| {
        let state = PENDING_WINDOW.take()?;
        state.hwnd.set(Some(hwnd));
        WINDOWS.with_borrow_mut(|windows| windows.push(Rc::clone(&state)));
        Some(state)
    })
}

pub(crate) fn lookup(hwnd: HWND) -> Option<Rc<WindowState>> {
    WINDOWS.with_borrow(|windows| {
        windows
            .iter()
            .find(|state| state.hwnd() == Some(hwnd))
            .cloned()
    })
}

pub(crate) fn register_pending(state: &Rc<WindowState>) -> PendingWindow {
    PENDING_WINDOW.set(Some(Rc::clone(state)));
    PendingWindow
}

pub(crate) struct PendingWindow;

impl Drop for PendingWindow {
    fn drop(&mut self) {
        PENDING_WINDOW.set(None);
    }
}

pub(crate) fn unregister(hwnd: HWND) {
    let state = WINDOWS.with_borrow_mut(|windows| {
        let index = windows
            .iter()
            .position(|state| state.hwnd() == Some(hwnd))?;
        Some(windows.swap_remove(index))
    });
    if let Some(state) = state {
        state.hwnd.set(None);
        for entry in state.controls.borrow().iter() {
            entry.set_hwnd(None);
        }
    }
}
