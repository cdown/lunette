use windows::Win32::Foundation::HWND;
#[cfg(feature = "testing")]
use windows::Win32::UI::WindowsAndMessaging::IDCANCEL;
use windows::Win32::UI::WindowsAndMessaging::{
    IDNO, IDOK, IDYES, MB_ICONERROR, MB_ICONQUESTION, MB_ICONWARNING, MB_OK, MB_OKCANCEL, MB_YESNO,
    MB_YESNOCANCEL, MESSAGEBOX_RESULT, MESSAGEBOX_STYLE,
};

use crate::sys;
#[cfg(feature = "testing")]
use crate::testing;
use crate::window::Window;

/// A message box with standard Windows buttons. Call [`show`](Self::show) to display a message or
/// [`yes_no`](Self::yes_no), [`ok_cancel`](Self::ok_cancel) or
/// [`yes_no_cancel`](Self::yes_no_cancel) to ask for a decision. Each waits for the user to dismiss
/// the box.
#[must_use = "call show, yes_no, ok_cancel or yes_no_cancel to display the alert"]
pub struct Alert {
    text: String,
    title: String,
    icon: MESSAGEBOX_STYLE,
    owner: Option<HWND>,
}

/// Prepare a message box without an owner, eg. to report an error before the main window opens. Use
/// [`Window::alert`] if you have a window.
pub fn alert(text: impl Into<String>) -> Alert {
    Alert {
        text: text.into(),
        title: program_name(),
        icon: MESSAGEBOX_STYLE(0),
        owner: None,
    }
}

fn program_name() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.file_stem()?.to_string_lossy().into_owned()))
        .unwrap_or_default()
}

impl Alert {
    /// Set the message box title. By default this is the owner's title or, without an owner, the
    /// executable name.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Use the warning icon in the message box.
    pub fn warning(mut self) -> Self {
        self.icon = MB_ICONWARNING;
        self
    }

    /// Use the error icon in the message box.
    pub fn error(mut self) -> Self {
        self.icon = MB_ICONERROR;
        self
    }

    /// Use the question mark icon in the message box.
    pub fn question(mut self) -> Self {
        self.icon = MB_ICONQUESTION;
        self
    }

    fn show_message_box(self, buttons: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
        #[cfg(feature = "testing")]
        if testing::intercepting_prompts() {
            let buttons = match buttons {
                MB_YESNO => vec![("Yes", IDYES), ("No", IDNO)],
                MB_OKCANCEL => vec![("OK", IDOK), ("Cancel", IDCANCEL)],
                MB_YESNOCANCEL => vec![("Yes", IDYES), ("No", IDNO), ("Cancel", IDCANCEL)],
                _ => vec![("OK", IDOK)],
            };
            let labels = buttons.iter().map(|&(label, _)| label.to_owned());
            let selected_button = testing::answer(testing::PromptInfo {
                title: self.title,
                heading: String::new(),
                text: self.text,
                buttons: labels.collect(),
            });
            return selected_button.map_or(IDCANCEL, |button| buttons[button].1);
        }
        sys::prompt::message_box(self.owner, &self.text, &self.title, buttons | self.icon)
    }

    /// Show the message with an OK button and wait for the user to dismiss it.
    pub fn show(self) {
        self.show_message_box(MB_OK);
    }

    /// Show Yes and No buttons and return `true` if the user chooses Yes.
    pub fn yes_no(self) -> bool {
        self.show_message_box(MB_YESNO) == IDYES
    }

    /// Show OK and Cancel buttons and return `true` if the user chooses OK.
    pub fn ok_cancel(self) -> bool {
        self.show_message_box(MB_OKCANCEL) == IDOK
    }

    /// Show Yes, No and Cancel buttons. Return `Some(true)` for Yes, `Some(false)` for No and
    /// `None` if the user cancels or closes the message box.
    pub fn yes_no_cancel(self) -> Option<bool> {
        match self.show_message_box(MB_YESNOCANCEL) {
            IDYES => Some(true),
            IDNO => Some(false),
            _ => None,
        }
    }
}

/// A dialog with custom buttons. Each [`button`](Self::button) has a value of type `T` which
/// [`show`](Self::show) returns if the user clicks it.
#[must_use = "call Prompt::show to display the prompt"]
pub struct Prompt<T> {
    title: String,
    heading: String,
    text: String,
    icon: sys::prompt::TaskIcon,
    labels: Vec<String>,
    values: Vec<T>,
    #[cfg(all(test, feature = "testing"))]
    test_button: Option<usize>,
}

/// Prepare a dialog with the given heading and no owner window. Add a [`button`](Prompt::button)
/// for each choice, then call [`Prompt::show`] to wait for an answer.
///
/// ```no_run
/// let action = lunette::prompt("The application crashed last time.")
///     .button("report", "Send a crash report")
///     .button("skip", "Not now")
///     .show();
/// ```
pub fn prompt<T>(heading: impl Into<String>) -> Prompt<T> {
    Prompt {
        title: program_name(),
        heading: heading.into(),
        text: String::new(),
        icon: sys::prompt::TaskIcon::None,
        labels: Vec::new(),
        values: Vec::new(),
        #[cfg(all(test, feature = "testing"))]
        test_button: None,
    }
}

impl<T> Prompt<T> {
    /// Set the title bar text. Defaults to the executable name.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Set the text shown below the heading.
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self
    }

    /// Use the information icon beside the heading.
    pub fn information(mut self) -> Self {
        self.icon = sys::prompt::TaskIcon::Information;
        self
    }

    /// Use the warning icon beside the heading.
    pub fn warning(mut self) -> Self {
        self.icon = sys::prompt::TaskIcon::Warning;
        self
    }

    /// Append a button labelled `label`. [`show`](Self::show) returns `Some(value)` when the user
    /// chooses it. Enter activates the first button by default.
    pub fn button(mut self, value: T, label: impl Into<String>) -> Self {
        self.labels.push(label.into());
        self.values.push(value);
        self
    }

    /// Show the dialog and wait for the user to choose a button. Return the button's value, or
    /// `None` if the user cancels or Windows fails to show the dialog.
    pub fn show(self) -> Option<T> {
        let selected_button = self.show_dialog()?;
        self.values.into_iter().nth(selected_button)
    }

    fn show_dialog(&self) -> Option<usize> {
        #[cfg(feature = "testing")]
        if testing::intercepting_prompts() {
            return testing::answer(testing::PromptInfo {
                title: self.title.clone(),
                heading: self.heading.clone(),
                text: self.text.clone(),
                buttons: self.labels.clone(),
            });
        }
        sys::prompt::task_dialog(
            &self.title,
            &self.heading,
            &self.text,
            self.icon,
            &self.labels,
            #[cfg(all(test, feature = "testing"))]
            self.test_button,
        )
    }
}

impl<Msg> Window<Msg> {
    /// Prepare a message box using this window's title. Showing it disables the window until the
    /// user dismisses the message box.
    pub fn alert(&self, text: impl Into<String>) -> Alert {
        let hwnd = self.hwnd();
        Alert {
            title: hwnd.map(sys::window::text).unwrap_or_default(),
            owner: hwnd,
            ..alert(text)
        }
    }

    /// Ask a Yes/No question and wait for the answer. Return `true` if the user chooses Yes.
    /// Equivalent to `window.alert(text).question().yes_no()`.
    pub fn confirm(&self, text: impl Into<String>) -> bool {
        self.alert(text).question().yes_no()
    }
}

#[cfg(all(test, feature = "testing"))]
mod tests {
    use super::prompt;
    use crate::sys;

    #[test]
    fn prompt_button_value_and_cancellation() {
        sys::desktop::use_test_desktop().unwrap();
        let ask = |button| {
            let mut dialog = prompt("It crashed last time.")
                .text("Would you like to report it?")
                .information()
                .button("report", "Report it")
                .button("skip", "Not now");
            dialog.test_button = button;
            dialog.show()
        };
        assert_eq!(ask(Some(0)), Some("report"));
        assert_eq!(ask(Some(1)), Some("skip"));
        assert_eq!(ask(None), None);
    }
}
