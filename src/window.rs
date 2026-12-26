use std::any::TypeId;
use std::marker::PhantomData;
use std::rc::Rc;

use crate::app::App;
use crate::control::{Control, Entry};
use crate::error::Result;
use crate::icon::Icon;
use crate::instance::Instance;
use crate::place;
use crate::state::{Event, SingleInstance, WindowOptions, WindowState, message_fn};
use crate::sys;
use crate::theme::Theme;
use crate::tray::TrayIcon;

/// The handle passed to [`App::handle_message`]. Use it on the window thread to post messages, show
/// dialogs or close the window.
pub struct Window<Msg> {
    state: Rc<WindowState>,
    message: PhantomData<fn() -> Msg>,
}

/// Configure a window with [`Window::builder`], then call [`run`](Self::run) to create it.
#[must_use = "call WindowBuilder::run to create the window"]
pub struct WindowBuilder<Msg> {
    title: String,
    visible: bool,
    centred: bool,
    minimise_button: bool,
    options: WindowOptions,
    message: PhantomData<fn() -> Msg>,
}

/// Create controls here and store their handles in your [`App`]. [`WindowBuilder::run`] passes the
/// `Ui` to `init` before calling [`App::layout`].
pub struct Ui<Msg> {
    window: Window<Msg>,
}

impl<Msg: Clone + 'static> Window<Msg> {
    /// Start configuring a window with the given title. [`WindowBuilder::run`] creates the window.
    pub fn builder(title: impl Into<String>) -> WindowBuilder<Msg> {
        WindowBuilder {
            title: title.into(),
            visible: true,
            centred: false,
            minimise_button: true,
            options: WindowOptions::default(),
            message: PhantomData,
        }
    }
}

impl<Msg: Clone + 'static> WindowBuilder<Msg> {
    /// Show the window on startup by default. Pass `false` to start the message loop with the
    /// window hidden until you call [`Window::show`].
    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// Add a tray icon when the window is created. The icon stays in the tray while the window is
    /// hidden.
    pub fn tray_icon(mut self, tray: TrayIcon<Msg>) -> Self {
        self.options.tray = Some(tray.map(message_fn));
        self
    }

    /// Hold the [`Instance`] for the lifetime of the window. When another copy calls
    /// [`ExistingInstance::post_request`](crate::ExistingInstance::post_request), lunette passes
    /// the request code to `on_request` and delivers the resulting message to
    /// [`App::handle_message`].
    pub fn single_instance(
        mut self,
        instance: Instance,
        on_request: impl Fn(u32) -> Msg + 'static,
    ) -> Self {
        self.options.instance = Some(SingleInstance {
            instance,
            on_request: Box::new(move |code| Box::new(on_request(code))),
        });
        self
    }

    /// Send `message` to [`App::handle_message`] at startup and whenever the active power plan
    /// changes. Read the current plan there as several changes can be coalesced.
    pub fn on_power_plan_change(mut self, message: Msg) -> Self {
        self.options.on_power_plan = Some(message_fn(message));
        self
    }

    /// Trim the process working set when the window is hidden and idle.
    pub fn trim_memory_when_hidden(mut self) -> Self {
        self.options.trim_memory_when_hidden = true;
        self
    }

    /// Centre the window on its monitor when it first opens.
    pub fn centred(mut self) -> Self {
        self.centred = true;
        self
    }

    /// Show the minimise button by default. Pass `false` to remove it.
    pub fn minimise_button(mut self, minimise_button: bool) -> Self {
        self.minimise_button = minimise_button;
        self
    }

    /// Set the colour scheme for the window and its controls. Defaults to [`Theme::System`].
    /// Windows high contrast settings take precedence.
    pub fn theme(mut self, theme: Theme) -> Self {
        self.options.theme = theme;
        self
    }

    /// Set the title bar, taskbar and Alt+Tab icon.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.options.icon = Some(icon);
        self
    }

    /// Send `message` to [`App::handle_message`] when the user tries to close the window or you
    /// call [`Window::request_close`]. The window stays open until you call [`Window::destroy`].
    ///
    /// Without a handler, a close request destroys the window and [`run`](Self::run) returns.
    pub fn on_close_request(mut self, message: Msg) -> Self {
        self.options.on_close_request = Some(message_fn(message));
        self
    }

    /// Send `message` to [`App::handle_message`] instead of minimising the window when the user
    /// presses the minimise button. Win+M sends the same message after minimising the window.
    pub fn on_minimise(mut self, message: Msg) -> Self {
        self.options.on_minimise = Some(message_fn(message));
        self
    }

    /// Create the window and run its message loop. Returns the application on exit.
    ///
    /// `init` receives a [`Ui`] to create the controls and returns the [`App`]. lunette then calls
    /// [`App::layout`] before showing the window and dispatches messages to
    /// [`App::handle_message`].
    ///
    /// The loop dispatches messages for all windows on this thread. On `WM_QUIT` it reposts the
    /// exit code for the outer loop.
    ///
    /// # Errors
    ///
    /// Returns an error if window creation or `GetMessageW` fails.
    pub fn run<A: App<Message = Msg>>(self, init: impl FnOnce(&Ui<Msg>) -> A) -> Result<A> {
        let mut running = AppWindow::start(self, init)?;
        while running.pump_once(true)? != PumpResult::Quit {}
        Ok(running.into_app())
    }
}

pub(crate) struct AppWindow<A: App> {
    window: Window<A::Message>,
    app: A,
    #[cfg(feature = "testing")]
    messages: Vec<A::Message>,
    // Keep the HWND valid while dropping the app on error.
    _teardown: Teardown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PumpResult {
    Dispatched,
    Idle,
    Quit,
}

impl<A: App> AppWindow<A> {
    pub(crate) fn start(
        builder: WindowBuilder<A::Message>,
        init: impl FnOnce(&Ui<A::Message>) -> A,
    ) -> Result<Self> {
        sys::comctl::init();
        debug_assert!(
            sys::comctl::is_v6(),
            "application manifest must specify comctl32 v6"
        );
        let class = match &builder.options.instance {
            Some(single) => single.instance.window_class_name().to_owned(),
            None => "lunette".to_owned(),
        };
        sys::window::register_class(&class)?;
        let state = Rc::new(WindowState::new(builder.options));
        let hwnd = sys::window::create(&state, &class, &builder.title, builder.minimise_button)?;
        state.init_window();
        let teardown = Teardown(Rc::clone(&state));
        let ui = Ui {
            window: Window {
                state,
                message: PhantomData,
            },
        };
        let app = init(&ui);
        place::install(&ui.window.state, app.layout());
        ui.window.state.apply_theme();
        if builder.centred {
            sys::window::centre(hwnd);
        }
        if builder.visible {
            sys::window::show(hwnd);
        }
        Ok(Self {
            window: ui.window,
            app,
            #[cfg(feature = "testing")]
            messages: Vec::new(),
            _teardown: teardown,
        })
    }

    pub(crate) fn pump_once(&mut self, wait: bool) -> Result<PumpResult> {
        self.dispatch_events();
        if let Some(panic) = sys::procedure::take_panic() {
            std::panic::resume_unwind(panic);
        }
        let state = &self.window.state;
        state.trim_if_idle();
        if state.is_destroy_pending()
            && let Some(hwnd) = state.hwnd()
        {
            sys::window::destroy(hwnd);
        }
        if state.hwnd().is_none() {
            return Ok(PumpResult::Quit);
        }
        let result = sys::message::pump(wait)?;
        if result == PumpResult::Quit
            && let Some(hwnd) = state.hwnd()
        {
            sys::window::destroy(hwnd);
        }
        Ok(result)
    }

    fn dispatch_events(&mut self) {
        let window = &self.window;
        while !window.state.is_destroy_pending()
            && let Some(event) = window.state.next_event()
        {
            let message = window.state.handle_event(event);
            window.state.schedule_trim();
            if let Some(message) = message.and_then(|message| message.downcast().ok()) {
                let message: A::Message = *message;
                #[cfg(feature = "testing")]
                self.messages.push(message.clone());
                self.app.handle_message(message, window);
            }
        }
    }

    pub(crate) fn into_app(self) -> A {
        self.app
    }

    #[cfg(feature = "testing")]
    pub(crate) fn app(&self) -> &A {
        &self.app
    }

    #[cfg(feature = "testing")]
    pub(crate) fn window(&self) -> &Window<A::Message> {
        &self.window
    }

    #[cfg(feature = "testing")]
    pub(crate) fn messages(&self) -> &[A::Message] {
        &self.messages
    }
}

impl<Msg: Clone + 'static> Window<Msg> {
    /// Queue `message` for [`App::handle_message`] after any pending messages. Posting from
    /// `handle_message` doesn't call it recursively.
    pub fn post_message(&self, message: Msg) {
        self.state.queue_event(Event::Posted(Box::new(message)));
    }

    /// Queue a close request as if the user had clicked the close button. If you registered a
    /// message with [`WindowBuilder::on_close_request`], lunette delivers it to
    /// [`App::handle_message`]. Otherwise it destroys the window.
    pub fn request_close(&self) {
        self.state.queue_event(Event::Close);
    }

    /// Hide the window and keep processing messages. Use [`show`](Self::show) to restore it.
    pub fn hide(&self) {
        if let Some(hwnd) = self.state.hwnd() {
            sys::window::hide(hwnd);
            self.state.schedule_trim();
        }
    }

    /// Show a hidden window or restore a minimised one and ask Windows to bring it to the
    /// foreground.
    pub fn show(&self) {
        if let Some(hwnd) = self.state.hwnd() {
            sys::window::show_and_activate(hwnd);
        }
    }

    /// Return whether the window is visible. A minimised window still counts as visible.
    pub fn is_visible(&self) -> bool {
        self.state.hwnd().is_some_and(sys::window::is_visible)
    }

    /// Return whether the window still exists, even if it is hidden.
    pub fn is_open(&self) -> bool {
        self.state.hwnd().is_some()
    }

    /// Repaint pending changes immediately, eg. to display a status message before a slow
    /// operation.
    pub fn repaint_now(&self) {
        if let Some(hwnd) = self.state.hwnd() {
            sys::window::repaint_now(hwnd);
        }
    }

    /// Destroy the window after the current message handler returns and discard pending messages.
    /// Call this from your [`WindowBuilder::on_close_request`] handler to finish closing without
    /// sending another close request.
    pub fn destroy(&self) {
        self.state.request_destroy();
    }
}

impl<Msg> Window<Msg> {
    pub(crate) fn state_rc(&self) -> &Rc<WindowState> {
        &self.state
    }

    pub(crate) fn hwnd(&self) -> Option<windows::Win32::Foundation::HWND> {
        self.state.hwnd()
    }

    #[cfg(feature = "testing")]
    pub(crate) fn state(&self) -> &WindowState {
        &self.state
    }
}

struct Teardown(Rc<WindowState>);

impl Drop for Teardown {
    fn drop(&mut self) {
        if let Some(hwnd) = self.0.hwnd() {
            sys::window::destroy(hwnd);
        }
    }
}

impl<Msg> Ui<Msg> {
    /// Borrow the window during initialisation, eg. to [post a message](Window::post_message) for
    /// delivery once the message loop starts.
    pub fn window(&self) -> &Window<Msg> {
        &self.window
    }
}

impl<Msg: 'static> Ui<Msg> {
    pub(crate) fn create_control<C: Control>(&self, text: &str, control: C) -> Rc<Entry<C>> {
        let message_type = Some(TypeId::of::<Msg>());
        place::create_control(&self.window.state, text, message_type, control)
    }
}
