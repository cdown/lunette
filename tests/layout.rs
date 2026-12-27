//! Tab order, panel visibility and DPI changes.

use lunette::testing::{Harness, Key};
use lunette::{
    App, CheckBox, ComboBox, Form, Label, LayoutNode, Panel, Sidebar, TextBox, Ui, Window, column,
    group, wrapped_text,
};

struct Settings {
    pages: Sidebar,
    vsync: CheckBox,
    advanced: Panel,
    filter: ComboBox<u32>,
    smooth: CheckBox,
    player: TextBox,
}

impl Settings {
    // Deliberately create controls out of tab order.
    fn new(ui: &Ui<()>) -> Self {
        let filter = ui.combo_box();
        filter.set_items([(4, "4x"), (16, "16x")]);
        Self {
            player: ui.text_box(),
            smooth: ui.check_box("&Smooth gradients"),
            filter,
            advanced: ui.panel(),
            vsync: ui.check_box("&Vertical sync"),
            pages: ui.sidebar(["Graphics", "Player"]),
        }
    }
}

impl App for Settings {
    type Message = ();

    fn layout(&self) -> LayoutNode {
        let advanced = group(
            "Advanced",
            column![Form::new().field("&Filter:", &self.filter), &self.smooth],
        );
        self.pages.with_pages([
            column![&self.vsync, self.advanced.wrap(advanced)],
            column![
                wrapped_text("This is the name that other players will see when you join a game."),
                Form::new().field("&Name:", &self.player),
            ],
        ])
    }

    fn handle_message(&mut self, (): (), _: &Window<()>) {}
}

fn start() -> Harness<Settings> {
    Harness::start(Window::builder("Settings"), Settings::new)
}

#[test]
fn tab_follows_layout_order() {
    let mut harness = start();
    for name in ["Pages", "Vertical sync", "Filter", "Smooth gradients"] {
        assert!(harness.has_focus(name), "expected focus on {name:?}");
        harness.press(Key::Tab);
    }
    assert!(
        harness.has_focus("Pages"),
        "Tab did not return to the first control"
    );
    harness.press_shifted(Key::Tab);
    assert!(harness.has_focus("Smooth gradients"));
}

#[test]
fn label_mnemonic_focuses_field() {
    let mut harness = start();
    harness.press_alt('f');
    assert!(harness.has_focus("Filter"));
}

#[test]
fn disabling_panel_disables_its_children() {
    let harness = start();
    harness.app().advanced.set_enabled(false);
    for name in ["Advanced", "Filter", "Smooth gradients"] {
        assert!(!harness.is_enabled(name), "{name:?} is still enabled");
    }
    assert!(harness.is_enabled("Vertical sync"));
}

#[test]
fn panel_stays_disabled_after_layout() {
    let harness = Harness::start(Window::builder("Settings"), |ui| {
        let settings = Settings::new(ui);
        settings.advanced.set_enabled(false);
        settings
    });
    assert!(!harness.is_enabled("Filter"));
}

#[test]
fn disabling_focused_control_advances_focus() {
    let mut harness = start();
    harness.press_alt('v');
    harness.app().vsync.set_enabled(false);
    assert!(harness.has_focus("Filter"));
}

#[test]
fn sidebar_page_selection() {
    let mut harness = start();
    harness.select_option("Pages", "Player");
    harness.type_text("Name", "Paul");
    assert_eq!(harness.app().player.text(), "Paul");
}

#[test]
#[should_panic(expected = "is hidden")]
fn hidden_page_rejects_input() {
    let mut harness = start();
    harness.app().pages.select_page(1);
    harness.click("Vertical sync");
}

#[test]
fn layout_survives_dpi_changes() {
    let mut harness = start();
    for dpi in [120, 144, 192, 96] {
        harness.set_dpi(dpi);
    }
}

#[test]
#[should_panic(
    expected = "invalid window layout at 192 DPI\n\"Waiting for a connection\" is clipped (needs"
)]
fn clipped_label_reports_layout_dpi_and_dimensions() {
    struct Status(Label);

    impl App for Status {
        type Message = ();

        fn layout(&self) -> LayoutNode {
            column![&self.0]
        }

        fn handle_message(&mut self, (): (), _: &Window<()>) {}
    }

    let mut harness = Harness::start(Window::builder("Status"), |ui| Status(ui.label("Ready")));
    harness.set_dpi(192);
    harness.app().0.set_text("Waiting for a connection");
    harness.assert_layout();
}

#[test]
#[should_panic(expected = "duplicate mnemonic Alt+S")]
fn reject_duplicate_mnemonics() {
    struct Clash;

    impl App for Clash {
        type Message = ();

        fn layout(&self) -> LayoutNode {
            column!["&Save", "&Send"]
        }

        fn handle_message(&mut self, (): (), _: &Window<()>) {}
    }

    Harness::start(Window::builder("Clash"), |_| Clash);
}
