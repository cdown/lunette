//! Window lifetime and message dispatch.

use lunette::testing::Harness;
use lunette::{
    App, Instance, InstanceClaim, LayoutNode, TrayIcon, Window, WindowBuilder, column, prompt,
};

#[derive(Default)]
struct TestApp {
    handling_message: bool,
    answers: Vec<Option<bool>>,
}

impl App for TestApp {
    type Message = &'static str;

    fn layout(&self) -> LayoutNode {
        column!["Hello"]
    }

    fn handle_message(&mut self, message: &'static str, window: &Window<&'static str>) {
        assert!(
            !self.handling_message,
            "reentrant message handler for {message:?}"
        );
        self.handling_message = true;
        match message {
            "close" => window.request_close(),
            "destroy" => window.destroy(),
            "post" => window.post_message("posted"),
            "ask" => self.answers.extend([
                Some(window.confirm("Really?")),
                window.alert("Save first?").yes_no_cancel(),
                prompt("It crashed last time.")
                    .button(true, "Report it")
                    .button(false, "Not now")
                    .show(),
            ]),
            _ => {}
        }
        self.handling_message = false;
    }
}

fn builder() -> WindowBuilder<&'static str> {
    Window::builder("lunette test")
}

fn start(builder: WindowBuilder<&'static str>) -> Harness<TestApp> {
    Harness::start(builder, |_| TestApp::default())
}

#[test]
fn run_returns_app_after_close() {
    let app = builder().visible(false).run(|ui| {
        ui.window().post_message("close");
        TestApp {
            answers: vec![Some(true)],
            ..TestApp::default()
        }
    });
    assert_eq!(app.unwrap().answers, [Some(true)]);
}

#[test]
fn posting_from_handler_preserves_message_order() {
    let mut harness = start(builder());
    harness.window().post_message("post");
    harness.window().post_message("already waiting");
    harness.run_until_idle();
    assert_eq!(harness.messages(), ["post", "already waiting", "posted"]);
}

#[test]
fn intercept_close_request_keeps_window_open() {
    let mut harness = start(builder().on_close_request("closing"));
    harness.window().request_close();
    harness.run_until_idle();
    assert!(harness.window().is_open());
    assert_eq!(harness.messages(), ["closing"]);
}

#[test]
fn intercept_minimise() {
    let mut harness = start(builder().on_minimise("minimising"));
    harness.minimise();
    assert_eq!(harness.messages(), ["minimising"]);
}

#[test]
fn tray_click_and_menu_send_messages() {
    let tray = TrayIcon::new("lunette test")
        .on_click("clicked")
        .menu_item("&Pause", "pause")
        .menu_item("E&xit", "exit");
    let mut harness = start(builder().tray_icon(tray));
    harness.click_tray_icon();
    harness.select_tray_item("Pause");
    harness.select_tray_item("Exit");
    assert_eq!(harness.messages(), ["clicked", "pause", "exit"]);
}

#[test]
fn hide_and_show() {
    let harness = start(builder());
    let window = harness.window();
    window.hide();
    assert!(!window.is_visible());
    window.show();
    assert!(window.is_visible());
}

#[test]
fn second_instance_can_contact_a_live_window() {
    let name = format!("lunette-test-{}", std::process::id());
    let InstanceClaim::Acquired(instance) = Instance::claim(&name) else {
        panic!("failed to claim {name:?} for the first instance");
    };
    let InstanceClaim::Unavailable(first) = Instance::claim(&name) else {
        panic!("second instance acquired {name:?}");
    };
    let on_request = |code| if code == 1 { "show" } else { "unknown" };
    let mut harness = start(builder().single_instance(instance, on_request));
    assert!(first.post_request(1));
    harness.run_until_idle();
    assert_eq!(harness.messages(), ["show"]);
    harness.close();
    assert!(
        !first.post_request(1),
        "request succeeded after window destruction"
    );
}

#[test]
fn initial_power_plan_notification() {
    let harness = start(builder().on_power_plan_change("power plan"));
    assert!(harness.messages().contains(&"power plan"));
}

#[test]
fn answer_and_cancel_prompts() {
    let mut harness = start(builder());
    harness.answer_prompts(|prompt| match prompt.text.as_str() {
        "Really?" => Some("Yes".to_owned()),
        "Save first?" => None,
        _ => Some("Not now".to_owned()),
    });
    harness.window().post_message("ask");
    harness.run_until_idle();
    assert_eq!(harness.app().answers, [Some(true), None, Some(false)]);
    assert_eq!(harness.prompts()[2].heading, "It crashed last time.");
}

#[test]
#[should_panic(expected = "unhandled prompt")]
fn reject_unhandled_prompt() {
    let mut harness = start(builder());
    harness.window().post_message("ask");
    harness.run_until_idle();
}
