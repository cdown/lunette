use std::fmt::Display;
use std::marker::PhantomData;
use std::ops::{Add, RangeInclusive, Sub};
use std::rc::Rc;
use std::str::FromStr;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Controls::{UDS_ARROWKEYS, UDS_HOTTRACK};
use windows::Win32::UI::WindowsAndMessaging::{ES_NUMBER, WINDOW_STYLE};

use super::text_box::Edit;
use crate::control::{Class, Control, Entry};
use crate::layout::{LayoutNode, Size, SizeHint};
use crate::sys;
use crate::sys::font::Font;
use crate::window::Ui;

/// Implement this for values that a [`NumberBox`] can display and parse. The field uses `Display`
/// when setting the value and `FromStr` when reading it.
pub trait NumberBoxValue: Copy + PartialEq + Display + FromStr + 'static {
    /// Restrict typing to digits, eg. for unsigned integers. Parsing still determines whether the
    /// input is valid.
    const DIGITS_ONLY: bool;
}

macro_rules! numbers {
    ($digits_only:literal: $($number:ty),*) => {
        $(impl NumberBoxValue for $number {
            const DIGITS_ONLY: bool = $digits_only;
        })*
    };
}

numbers!(true: u8, u16, u32, u64, usize);
numbers!(false: i8, i16, i32, i64, isize, f32, f64);

/// A numeric input field with optional spin buttons. The user can leave the field empty or enter an
/// incomplete number.
#[derive(Clone)]
pub struct NumberBox<T> {
    entry: Rc<Entry<Edit>>,
    spinner: Option<Rc<Entry<Spinner>>>,
    number: PhantomData<T>,
}

impl<T: NumberBoxValue> NumberBox<T> {
    /// Send `message` to [`App::handle_message`](crate::App::handle_message) when the user edits
    /// the text or steps the value. [`value`](Self::value) can still return `None` during an edit.
    #[must_use]
    #[track_caller]
    pub fn on_change<M: Clone + 'static>(self, message: M) -> Self {
        self.entry.set_message(message);
        self
    }

    /// Parse the current text as `T`, returning `None` for empty or invalid input. Leading and
    /// trailing whitespace is stripped and commas are converted to decimal points.
    pub fn value(&self) -> Option<T> {
        read_value(&self.entry)
    }

    /// Display `value` without triggering [`on_change`](Self::on_change). This doesn't enforce the
    /// spin button range.
    pub fn set_value(&self, value: T) {
        self.entry
            .without_notifications(|| write_value(&self.entry, value));
    }
}

impl<T> NumberBox<T> {
    /// Enable or disable both the field and any spin buttons.
    pub fn set_enabled(&self, enabled: bool) {
        self.entry.set_enabled(enabled);
        if let Some(spinner) = &self.spinner {
            spinner.set_enabled(enabled);
        }
    }
}

super::in_layout!(NumberBox<T>, |number_box: &NumberBox<T>| {
    let edit = LayoutNode::control(number_box.entry.index);
    match &number_box.spinner {
        Some(spinner) => {
            LayoutNode::row_with_spacing([edit, LayoutNode::control(spinner.index)], 0)
        }
        None => edit,
    }
});

fn read_value<T: NumberBoxValue>(edit: &Entry<Edit>) -> Option<T> {
    let text = sys::window::text(edit.hwnd()?);
    text.trim().replace(',', ".").parse().ok()
}

fn write_value<T: NumberBoxValue>(edit: &Entry<Edit>, value: T) {
    if let Some(hwnd) = edit.hwnd() {
        sys::control::set_text(hwnd, &value.to_string());
    }
}

impl<Msg: Clone + 'static> Ui<Msg> {
    /// Create an empty numeric field about six characters wide. Use [`spin_box`](Self::spin_box) to
    /// add up and down buttons.
    pub fn number_box<T: NumberBoxValue>(&self) -> NumberBox<T> {
        let edit = Edit {
            style: if T::DIGITS_ONLY { ES_NUMBER } else { 0 },
            chars: Some(6),
        };
        NumberBox {
            entry: self.create_control("", edit),
            spinner: None,
            number: PhantomData,
        }
    }

    /// Create an empty numeric field with spin buttons. The buttons and Up/Down keys change the
    /// value by `step` within `range`.
    ///
    /// If the input is empty or invalid, Up selects the lower bound and Down the upper bound. The
    /// range only applies when stepping. Validate typed values separately.
    ///
    /// For fractional steps use a fixed-point type. Floating-point types don't implement `Ord`.
    ///
    /// # Panics
    ///
    /// Panics if `step` exceeds the range width.
    #[track_caller]
    pub fn spin_box<T>(&self, range: RangeInclusive<T>, step: T) -> NumberBox<T>
    where
        T: NumberBoxValue + Ord + Add<Output = T> + Sub<Output = T>,
    {
        let (low, high) = range.into_inner();
        assert!(step <= high - low, "spin box step exceeds range");
        let number_box = self.number_box::<T>();
        let edit = Rc::clone(&number_box.entry);
        let on_step = move |up| {
            let next = match read_value::<T>(&edit) {
                Some(value) if up => value.clamp(low, high - step) + step,
                Some(value) => value.clamp(low + step, high) - step,
                None if up => low,
                None => high,
            };
            write_value(&edit, next);
        };
        let spinner = self.create_control("", Spinner(Box::new(on_step)));
        if let (Some(edit), Some(spinner)) = (number_box.entry.hwnd(), spinner.hwnd()) {
            sys::control::init_spinner(spinner, edit);
        }
        NumberBox {
            spinner: Some(spinner),
            ..number_box
        }
    }
}

// The Win32 up-down control only handles integers. Apply the step in T instead.
struct Spinner(Box<dyn Fn(bool)>);

impl Control for Spinner {
    fn class(&self) -> Class {
        Class {
            name: "msctls_updown32",
            style: WINDOW_STYLE(UDS_ARROWKEYS | UDS_HOTTRACK),
            ..Class::default()
        }
    }

    // Match the scroll bar width.
    fn size_hint(&self, _: &Entry, font: &Font) -> SizeHint {
        SizeHint {
            size: Size {
                width: font.px(17),
                height: font.line_height() + font.px(8),
            },
            stretch: false,
        }
    }

    fn on_step(&self, spinner: HWND, up: bool) {
        sys::control::reset_spinner(spinner);
        (self.0)(up);
    }
}
