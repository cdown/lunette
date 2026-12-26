//! Safe Rust bindings for native Windows controls.
//!
//! Start with [`Window::builder`] and pass a closure to [`WindowBuilder::run`]. Use the [`Ui`] in
//! that closure to create controls and return your [`App`] with their handles.
//!
//! lunette calls [`App::layout`] once to arrange the controls. Register messages for the
//! actions you want to handle, eg. with [`Button::on_click`]. When the user clicks the
//! button, lunette passes the message to [`App::handle_message`].

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;

mod app;
mod control;
mod controls;
mod error;
mod icon;
mod instance;
mod layout;
mod place;
mod prompt;
mod state;
mod sys;
#[cfg(feature = "testing")]
pub mod testing;
mod theme;
mod tray;
mod window;

pub use app::App;
pub use controls::{
    Button, CheckBox, CheckList, ComboBox, Label, NumberBox, NumberBoxValue, RadioGroup, TextBox,
    TextView, TriStateCheckBox,
};
pub use error::{Error, Result};
pub use icon::Icon;
pub use instance::{ExistingInstance, Instance, InstanceClaim};
pub use layout::{
    Form, LabelColumn, LayoutNode, Panel, Sidebar, grid, group, spacer, wrapped_text,
};
pub use prompt::{Alert, Prompt, alert, prompt};
pub use theme::Theme;
pub use tray::TrayIcon;
pub use window::{Ui, Window, WindowBuilder};
