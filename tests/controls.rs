//! Control input, selection and notifications.

use lunette::testing::{Harness, Key};
use lunette::{
    App, Button, CheckBox, CheckList, ComboBox, Form, LayoutNode, NumberBox, RadioGroup, TextBox,
    TriStateCheckBox, Ui, Window, column, row,
};

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    TurboChanged,
    QualityChanged,
    WidthChanged,
    NameChanged,
    FovChanged,
    FpsChanged,
    ToggleAllFixes,
    FixToggled(&'static str, bool),
    FixSelected(&'static str),
    Save,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Quality {
    Low,
    High,
}

struct Settings {
    turbo: CheckBox,
    quality: RadioGroup<Quality>,
    width: ComboBox<u32>,
    name: TextBox,
    fov: NumberBox<f32>,
    fps: NumberBox<u32>,
    all_fixes: TriStateCheckBox,
    fixes: CheckList<&'static str>,
    save: Button,
    cancel: Button,
}

impl Settings {
    fn new(ui: &Ui<Msg>) -> Self {
        let width = ui.combo_box().on_change(Msg::WidthChanged);
        width.set_items([(800, "800 pixels"), (1920, "1920 pixels")]);
        let fixes = ui
            .check_list()
            .on_toggle(Msg::FixToggled)
            .on_select(Msg::FixSelected);
        fixes.set_items([
            ("door", "Unlock the door", true),
            ("lift", "Repair the lift", false),
        ]);
        Self {
            turbo: ui.check_box("&Turbo").on_change(Msg::TurboChanged),
            quality: ui
                .radio_group([(Quality::Low, "&Low"), (Quality::High, "&High")])
                .on_change(Msg::QualityChanged),
            width,
            name: ui.text_box().max_length(6).on_change(Msg::NameChanged),
            fov: ui.number_box().on_change(Msg::FovChanged),
            fps: ui.spin_box(30..=1000, 10).on_change(Msg::FpsChanged),
            all_fixes: ui
                .tri_state_check_box("&All fixes")
                .on_click(Msg::ToggleAllFixes),
            fixes,
            save: ui.button("Save").activate_on_enter().on_click(Msg::Save),
            cancel: ui
                .button("Cancel")
                .activate_on_escape()
                .on_click(Msg::Cancel),
        }
    }
}

impl App for Settings {
    type Message = Msg;

    fn layout(&self) -> LayoutNode {
        column![
            &self.turbo,
            Form::new()
                .field("Quality:", &self.quality)
                .field("&Width:", &self.width)
                .field("&Name:", &self.name)
                .field("Field of &view:", &self.fov)
                .field("&Frame rate:", &self.fps),
            &self.all_fixes,
            "Fi&xes:",
            &self.fixes,
            row![&self.save, &self.cancel],
        ]
    }

    fn handle_message(&mut self, _: Msg, _: &Window<Msg>) {}
}

fn start() -> Harness<Settings> {
    Harness::start(Window::builder("Settings"), Settings::new)
}

#[test]
fn button_click_sends_message() {
    let mut harness = start();
    harness.click("Save");
    assert_eq!(harness.messages(), [Msg::Save]);
}

#[test]
fn default_and_cancel_shortcuts() {
    let mut harness = start();
    harness.press(Key::Enter);
    harness.press(Key::Escape);
    assert_eq!(harness.messages(), [Msg::Save, Msg::Cancel]);
}

#[test]
fn disabled_default_ignores_enter() {
    let mut harness = start();
    harness.app().save.set_enabled(false);
    harness.press(Key::Enter);
    assert_eq!(harness.messages(), []);
}

#[test]
fn check_box_notifies_on_each_toggle() {
    let mut harness = start();
    harness.click("Turbo");
    assert!(harness.app().turbo.is_checked());
    harness.click("Turbo");
    assert!(!harness.app().turbo.is_checked());
    assert_eq!(harness.messages(), [Msg::TurboChanged, Msg::TurboChanged]);
}

#[test]
fn tri_state_click_preserves_indeterminate_state() {
    let mut harness = start();
    harness.app().all_fixes.set_state(None);
    harness.click("All fixes");
    assert_eq!(harness.messages(), [Msg::ToggleAllFixes]);
    assert_eq!(harness.app().all_fixes.state(), None);
}

#[test]
fn select_radio_button_by_mouse_and_keyboard() {
    let mut harness = start();
    harness.click("Low");
    assert_eq!(harness.app().quality.value(), Some(Quality::Low));
    harness.press_alt('l');
    harness.press(Key::Right);
    assert_eq!(harness.app().quality.value(), Some(Quality::High));
}

#[test]
fn combo_box_selected_value() {
    let mut harness = start();
    assert_eq!(harness.app().width.value(), None);
    harness.select_option("Width", "1920 pixels");
    assert_eq!(harness.app().width.value(), Some(1920));
    assert_eq!(harness.messages(), [Msg::WidthChanged]);
}

#[test]
fn combo_box_preserves_selection_by_value() {
    let harness = start();
    let width = &harness.app().width;
    width.select(&800);
    width.set_items([(640, "640 pixels"), (800, "800 pixels")]);
    assert_eq!(width.value(), Some(800));
    width.set_items([(1280, "1280 pixels")]);
    assert_eq!(width.value(), None);
}

#[test]
fn text_box_enforces_length_limit() {
    let mut harness = start();
    harness.type_text("Name", "Jaguar warrior");
    assert_eq!(harness.app().name.text(), "Jaguar");
}

#[test]
fn number_box_accepts_decimal_comma() {
    let mut harness = start();
    for (typed, value) in [("7", Some(7.0)), (",5", Some(7.5)), ("x", None)] {
        harness.type_text("Field of view", typed);
        assert_eq!(harness.app().fov.value(), value, "after typing {typed:?}");
    }
}

#[test]
fn unsigned_input_filters_non_digits() {
    let mut harness = start();
    harness.type_text("Frame rate", "1-2.5x");
    assert_eq!(harness.app().fps.value(), Some(125));
}

#[test]
fn spin_box_clamps_to_range() {
    let mut harness = start();
    let fps = harness.app().fps.clone();
    fps.set_value(985);
    harness.press_alt('f');
    let mut values = Vec::new();
    for key in [Key::Up, Key::Up, Key::Down] {
        harness.press(key);
        values.push(fps.value());
    }
    assert_eq!(values, [Some(995), Some(1000), Some(990)]);
}

#[test]
fn check_list_selection_and_toggle() {
    let mut harness = start();
    harness.select_list_item("Fixes", "Unlock the door");
    harness.toggle_list_item("Fixes", "Repair the lift");
    assert_eq!(
        harness.messages(),
        [
            Msg::FixSelected("door"),
            Msg::FixSelected("lift"),
            Msg::FixToggled("lift", true),
        ]
    );
    assert_eq!(harness.app().fixes.checked_values(), ["door", "lift"]);
}

#[test]
fn programmatic_changes_skip_notifications() {
    let mut harness = start();
    let app = harness.app();
    app.turbo.set_checked(true);
    app.quality.select(&Quality::High);
    app.width.select(&1920);
    app.fov.set_value(75.0);
    app.fps.set_value(60);
    app.all_fixes.set_state(Some(true));
    app.fixes.set_checked(&"lift", true);
    harness.run_until_idle();
    assert_eq!(harness.messages(), []);
}

#[test]
#[should_panic(expected = "message type")]
fn reject_mismatched_message_type() {
    Harness::start(Window::builder("Settings"), |ui| {
        let settings = Settings::new(ui);
        let _ = settings.cancel.clone().on_click("not a Msg");
        settings
    });
}
