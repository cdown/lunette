# lunette

lunette is a small (both in LOC and runtime costs) Rust library for small
Windows programs.

The goal is that any application using it should ideally be totally isolated
from having to write unsafe code for the UI.

Features:

- Layout controls
- DPI handling
- Dark/light mode
- Keyboard controls
- ...and probably some things I forgot

![](docs/gallery-light.png) ![The gallery in a dark theme](docs/gallery-dark.png)

## Example

As a very basic example of how to use lunette:

```rust,no_run
use lunette::{App, Button, CheckBox, ComboBox, Form, LayoutNode, Window, column, row, spacer};

#[derive(Clone)]
enum Msg {
    Changed,
    Apply,
}

struct Settings {
    turbo: CheckBox,
    speed: ComboBox<u32>,
    apply: Button,
}

impl App for Settings {
    type Message = Msg;

    fn layout(&self) -> LayoutNode {
        column![
            &self.turbo,
            Form::new().field("Maximum &speed:", &self.speed),
            row![spacer(), &self.apply],
        ]
    }

    fn handle_message(&mut self, message: Msg, _: &Window<Msg>) {
        match message {
            Msg::Changed => self.apply.set_enabled(true),
            Msg::Apply => {
                let turbo = if self.turbo.is_checked() { "on" } else { "off" };
                println!("turbo boost {turbo}");
                if let Some(mhz) = self.speed.value() {
                    println!("maximum speed {mhz} MHz");
                }
                self.apply.set_enabled(false);
            }
        }
    }
}

fn main() -> lunette::Result<()> {
    Window::builder("Settings").run(|ui| {
        let speed = ui.combo_box().on_change(Msg::Changed);
        speed.set_items([(2500, "2.5 GHz"), (3600, "3.6 GHz")]);
        Settings {
            turbo: ui.check_box("&Turbo boost").on_change(Msg::Changed),
            speed,
            apply: ui.button("Apply").activate_on_enter().on_click(Msg::Apply),
        }
    })?;
    Ok(())
}
```

## Manifest

lunette needs Windows 10 or later, and an application manifest that asks for
version 6 of the common controls and per-monitor DPI awareness, take a look at
[res/app.manifest](res/app.manifest).

Then in `build.rs` you can put something like:

```rust,no_run
fn main() {
    let manifest = std::path::absolute("app.manifest").unwrap();
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg=/MANIFESTINPUT:{}", manifest.display());
}
```
