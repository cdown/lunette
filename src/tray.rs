/// A notification area icon and optional context menu. Attach it with
/// [`WindowBuilder::tray_icon`](crate::WindowBuilder::tray_icon). The icon stays in the tray when
/// the window is hidden.
#[must_use]
pub struct TrayIcon<Msg> {
    pub(crate) tooltip: String,
    pub(crate) on_click: Option<Msg>,
    pub(crate) items: Vec<TrayItem<Msg>>,
}

pub(crate) struct TrayItem<Msg> {
    pub(crate) label: String,
    pub(crate) message: Msg,
}

impl<Msg> TrayIcon<Msg> {
    /// Configure a tray icon with `tooltip` as its hover text. The image comes from
    /// [`WindowBuilder::icon`](crate::WindowBuilder::icon).
    pub fn new(tooltip: impl Into<String>) -> Self {
        Self {
            tooltip: tooltip.into(),
            on_click: None,
            items: Vec::new(),
        }
    }

    /// Send `message` to [`App::handle_message`](crate::App::handle_message) when the user
    /// activates the icon by mouse or keyboard, eg. to [show the window](crate::Window::show).
    pub fn on_click(mut self, message: Msg) -> Self {
        self.on_click = Some(message);
        self
    }

    /// Append `label` to the right-click menu. Selecting it sends `message` to
    /// [`App::handle_message`](crate::App::handle_message).
    pub fn menu_item(mut self, label: impl Into<String>, message: Msg) -> Self {
        self.items.push(TrayItem {
            label: label.into(),
            message,
        });
        self
    }

    pub(crate) fn map<Other>(self, convert: impl Fn(Msg) -> Other) -> TrayIcon<Other> {
        let items = self.items.into_iter().map(|item| TrayItem {
            label: item.label,
            message: convert(item.message),
        });
        TrayIcon {
            tooltip: self.tooltip,
            items: items.collect(),
            on_click: self.on_click.map(&convert),
        }
    }
}
