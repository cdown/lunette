use crate::sys;
use crate::sys::theme::Brush;

/// The colour scheme for a window and its controls. Set it with
/// [`WindowBuilder::theme`](crate::WindowBuilder::theme). Windows high contrast settings take
/// precedence.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    /// Follow the Windows app theme and update the window when it changes. This is the default.
    #[default]
    System,
    /// Use the light theme regardless of the app theme setting.
    Light,
    /// Use the dark theme regardless of the app theme setting.
    Dark,
}

impl Theme {
    pub(crate) fn is_dark(self) -> bool {
        !sys::theme::is_high_contrast()
            && match self {
                Self::Light => false,
                Self::Dark => true,
                Self::System => sys::theme::is_app_theme_dark(),
            }
    }
}

// Windows 11 dark dialog colours in COLORREF format (0x00BBGGRR).
pub(crate) struct Dark {
    pub(crate) background: Brush,
    pub(crate) field: Brush,
}

impl Dark {
    pub(crate) const BACKGROUND: u32 = 0x0020_2020;
    pub(crate) const TEXT: u32 = 0x00ff_ffff;
    pub(crate) const FIELD: u32 = 0x002b_2b2b;
    pub(crate) const DISABLED: u32 = 0x0078_7878;

    pub(crate) fn new() -> Self {
        Self {
            background: Brush::solid(Self::BACKGROUND),
            field: Brush::solid(Self::FIELD),
        }
    }
}

#[cfg(all(test, feature = "testing"))]
mod tests {
    use super::Theme;
    use crate::sys::inspect;
    use crate::testing::Harness;
    use crate::{
        App, Button, CheckBox, CheckList, ComboBox, LayoutNode, RadioGroup, TextBox, Window,
        column, group,
    };

    struct Settings {
        turbo: CheckBox,
        quality: RadioGroup<u32>,
        width: ComboBox<u32>,
        name: TextBox,
        fixes: CheckList<u32>,
        save: Button,
        disabled: Button,
    }

    impl App for Settings {
        type Message = ();

        fn layout(&self) -> LayoutNode {
            let inside = column![&self.turbo, &self.quality, &self.width, &self.name];
            column![
                "Settings",
                group("Display", inside),
                &self.fixes,
                &self.save,
                &self.disabled,
            ]
        }

        fn handle_message(&mut self, (): (), _: &Window<()>) {}
    }

    #[test]
    fn dark_mode_control_contrast() {
        let builder = Window::builder("Settings").theme(Theme::Dark);
        let harness = Harness::start(builder, |ui| {
            let width = ui.combo_box();
            width.set_items([(800, "800 pixels")]);
            width.select(&800);
            let fixes = ui.check_list();
            fixes.set_items([(1, "Unlock the door", true)]);
            Settings {
                turbo: ui.check_box("Turbo"),
                quality: ui.radio_group([(1, "Low"), (2, "High")]),
                width,
                name: ui.text_box(),
                fixes,
                save: ui.button("Save"),
                disabled: ui.button("Disabled"),
            }
        });
        harness.app().disabled.set_enabled(false);
        for entry in harness.window().state().controls() {
            let class = entry.class.name;
            let brightness = inspect::brightness(entry.hwnd().unwrap());
            let median = brightness[brightness.len() / 2];
            assert!(
                median < 80,
                "{class} background too bright (median {median})"
            );
            if class == "EDIT" {
                continue;
            }
            let text = brightness[brightness.len() - 1];
            if entry.is_enabled() {
                assert!(text > 220, "{class} text too dark (brightness {text})");
            } else {
                assert!(
                    text < 160,
                    "disabled {class} text too bright (brightness {text})"
                );
            }
        }
    }
}
