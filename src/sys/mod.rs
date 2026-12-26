#![expect(unsafe_code, reason = "Win32 FFI is confined to this module")]

pub(crate) mod comctl;
pub(crate) mod control;
#[cfg(feature = "testing")]
pub(crate) mod desktop;
pub(crate) mod font;
pub(crate) mod icon;
#[cfg(feature = "testing")]
pub(crate) mod inspect;
pub(crate) mod instance;
pub(crate) mod list;
pub(crate) mod memory;
pub(crate) mod menu;
pub(crate) mod message;
pub(crate) mod paint;
pub(crate) mod power;
pub(crate) mod procedure;
pub(crate) mod prompt;
pub(crate) mod send;
pub(crate) mod theme;
pub(crate) mod tray;
pub(crate) mod window;
