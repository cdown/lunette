use crate::layout::LayoutNode;
use crate::window::Window;

/// Implement this on the struct that holds the window's controls and application state.
///
/// [`WindowBuilder::run`](crate::WindowBuilder::run) calls [`layout`](Self::layout) once, then
/// [`handle_message`](Self::handle_message) for each application message.
pub trait App {
    /// The type of message passed to [`handle_message`](Self::handle_message), usually an enum.
    ///
    /// Registering a control handler with a different message type panics.
    type Message: Clone + 'static;

    /// Return a [`LayoutNode`] tree describing how to arrange the controls created in `init`.
    ///
    /// lunette calls this once after `init` returns and uses the layout to size the window.
    /// A DPI change recalculates the sizes and positions using the same layout.
    fn layout(&self) -> LayoutNode;

    /// Handle a message from a control, the window or [`Window::post_message`].
    ///
    /// The message loop calls this on the window thread. Update the application state and
    /// controls here, eg. enable the Apply button when a setting changes.
    ///
    /// Messages posted during `handle_message` stay queued until it returns.
    fn handle_message(&mut self, message: Self::Message, window: &Window<Self::Message>);
}
