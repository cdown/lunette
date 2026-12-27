//! Run with `cargo run --example gallery`. Pass `-- --dark` or `-- --light` to override the system
//! theme.

#![windows_subsystem = "windows"]

use lunette::{
    App, Button, CheckBox, CheckList, ComboBox, Form, Label, LayoutNode, NumberBox, Panel,
    RadioGroup, Sidebar, TextBox, TextView, Theme, TriStateCheckBox, Window, column, grid, group,
    row, spacer, wrapped_text,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Fullscreen,
    Windowed,
}

#[derive(Clone)]
enum Msg {
    ModeChanged,
    RendererChanged,
    FpsChanged,
    NameChanged,
    FixToggled(&'static str, bool),
    ToggleAllFixes,
    FixSelected(&'static str),
    CopyLog,
    Close,
}

const FIXES: [(&str, &str); 5] = [
    ("door", "Unlock the door to the generator room"),
    ("lift", "Fix the lift in the Hong Kong canals"),
    ("vent", "Open the vent above the warehouse"),
    ("ammo", "Count ammunition picked up from bodies"),
    ("doors", "Close doors that open into walls"),
];

struct Gallery {
    pages: Sidebar,
    turbo: CheckBox,
    mode: RadioGroup<Mode>,
    windowed: Panel,
    size: ComboBox<(u32, u32)>,
    renderer: ComboBox<&'static str>,
    fov: NumberBox<f32>,
    fps: NumberBox<u32>,
    name: TextBox,
    all_fixes: TriStateCheckBox,
    fixes: CheckList<&'static str>,
    about: Label,
    log: TextView,
    copy_log: Button,
    status: Label,
    close: Button,
}

impl Gallery {
    fn new(ui: &lunette::Ui<Msg>) -> Self {
        let size = ui.combo_box();
        size.set_items(
            [(1920, 1080), (1280, 720), (800, 600)]
                .map(|(width, height)| ((width, height), format!("{width} \u{d7} {height}"))),
        );
        size.select(&(1280, 720));
        let renderer = ui.combo_box().on_change(Msg::RendererChanged);
        renderer.set_items(["Direct3D 12", "Software"].map(|name| (name, name)));
        renderer.select(&"Direct3D 12");
        let mode = ui
            .radio_group([
                (Mode::Fullscreen, "&Fullscreen"),
                (Mode::Windowed, "&Windowed"),
            ])
            .on_change(Msg::ModeChanged);
        mode.select(&Mode::Windowed);
        let fov = ui.number_box();
        fov.set_value(75.0);
        let fixes = ui
            .check_list()
            .visible_rows(5)
            .on_toggle(Msg::FixToggled)
            .on_select(Msg::FixSelected);
        fixes.set_items(
            FIXES
                .iter()
                .enumerate()
                .map(|(index, &(value, text))| (value, text, index % 2 == 0)),
        );
        let log = ui.text_view().height_in_lines(4);
        log.set_text("starting the game\nloading 01_NYC_UNATCOIsland\nloaded map in 1.2 seconds");
        let gallery = Self {
            pages: ui.sidebar(["Settings", "Lists", "Layout"]),
            turbo: ui.check_box("T&urbo boost"),
            mode,
            windowed: ui.panel(),
            size,
            renderer,
            fov,
            fps: ui.spin_box(30..=1000, 1).on_change(Msg::FpsChanged),
            name: ui.text_box().on_change(Msg::NameChanged),
            all_fixes: ui
                .tri_state_check_box("&All fixes")
                .on_click(Msg::ToggleAllFixes),
            fixes,
            about: ui
                .label("Select a fix to read about it.")
                .height_in_lines(2),
            log,
            copy_log: ui.button("&Copy the log").on_click(Msg::CopyLog),
            status: ui.label("Nothing has happened yet.").height_in_lines(1),
            close: ui.button("Close").activate_on_enter().on_click(Msg::Close),
        };
        gallery.fps.set_value(120);
        gallery.update_select_all();
        gallery
    }

    fn update_select_all(&self) {
        let nr_checked = self.fixes.checked_values().len();
        self.all_fixes.set_state(match nr_checked {
            0 => Some(false),
            n if n == FIXES.len() => Some(true),
            _ => None,
        });
    }

    fn status_text(&self, message: &Msg) -> String {
        match message {
            Msg::ModeChanged => match self.mode.value() {
                Some(Mode::Fullscreen) => "Fullscreen".to_owned(),
                Some(Mode::Windowed) => "Windowed".to_owned(),
                None => "No display mode selected".to_owned(),
            },
            Msg::RendererChanged => match self.renderer.value() {
                Some(renderer) => format!("Using the {renderer} renderer"),
                None => "No renderer selected".to_owned(),
            },
            Msg::FpsChanged => match self.fps.value() {
                Some(fps) => format!("{fps} frames a second"),
                None => "Enter a whole number for the frame limit".to_owned(),
            },
            Msg::NameChanged => format!("Name: {}", self.name.text()),
            Msg::FixToggled(fix, checked) => {
                format!("{fix} {}", if *checked { "on" } else { "off" })
            }
            Msg::ToggleAllFixes => match self.all_fixes.state() {
                Some(true) => "Enabled all fixes".to_owned(),
                Some(false) => "Disabled all fixes".to_owned(),
                None => "Some fixes enabled".to_owned(),
            },
            Msg::FixSelected(fix) => format!("{fix} selected"),
            Msg::CopyLog => "Copied the log".to_owned(),
            Msg::Close => "Closing".to_owned(),
        }
    }
}

impl App for Gallery {
    type Message = Msg;

    fn layout(&self) -> LayoutNode {
        let settings = column![
            group(
                "Display",
                Form::new()
                    .field("Mode:", &self.mode)
                    .field("Window &size:", self.windowed.wrap(&self.size))
                    .field("&Renderer:", &self.renderer)
                    .field("Field of &view:", row![&self.fov, "degrees across"])
                    .field("&Frame limit:", row![&self.fps, "frames a second"]),
            ),
            group(
                "Game",
                column![&self.turbo, Form::new().field("&Name:", &self.name)]
            ),
        ];
        let lists = column![
            &self.all_fixes,
            &self.fixes,
            &self.about,
            "&Log:",
            &self.log,
            row![spacer(), &self.copy_log],
        ];
        let layout = column![
            wrapped_text(
                "A window is made to fit its layout, so nothing here says how big it is. This \
                 paragraph wraps at the edge of its column."
            ),
            group(
                "A grid",
                grid(3, ["One", "Two", "Three", "Four", "Five", "Six", "Seven"])
            ),
        ];
        column![
            self.pages.with_pages([settings, lists, layout]),
            &self.status,
            row![spacer(), &self.close],
        ]
    }

    fn handle_message(&mut self, message: Msg, window: &Window<Msg>) {
        match &message {
            Msg::ModeChanged => self
                .windowed
                .set_enabled(self.mode.value() == Some(Mode::Windowed)),
            Msg::FixToggled(..) => self.update_select_all(),
            Msg::ToggleAllFixes => {
                let checked = self.all_fixes.state() != Some(true);
                for &(value, _) in &FIXES {
                    self.fixes.set_checked(&value, checked);
                }
                self.update_select_all();
            }
            Msg::FixSelected(fix) => {
                if let Some(&(_, text)) = FIXES.iter().find(|(value, _)| value == fix) {
                    self.about
                        .set_text(&format!("{text}. This takes effect when the game starts."));
                }
            }
            Msg::CopyLog => self.log.copy_all(),
            Msg::Close => window.destroy(),
            Msg::RendererChanged | Msg::FpsChanged | Msg::NameChanged => {}
        }
        self.status.set_text(&self.status_text(&message));
    }
}

fn main() -> lunette::Result<()> {
    let theme = match std::env::args().nth(1).as_deref() {
        Some("--dark") => Theme::Dark,
        Some("--light") => Theme::Light,
        _ => Theme::System,
    };
    Window::builder("lunette gallery")
        .theme(theme)
        .run(Gallery::new)
        .map(drop)
}
