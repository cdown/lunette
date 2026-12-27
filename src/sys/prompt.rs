use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Controls::{
    TASKDIALOG_BUTTON, TASKDIALOGCONFIG, TASKDIALOGCONFIG_0, TD_INFORMATION_ICON, TD_WARNING_ICON,
    TDF_ALLOW_DIALOG_CANCELLATION, TaskDialogIndirect,
};
#[cfg(all(test, feature = "testing"))]
use windows::Win32::UI::WindowsAndMessaging::IDCANCEL;
use windows::Win32::UI::WindowsAndMessaging::{MESSAGEBOX_RESULT, MESSAGEBOX_STYLE, MessageBoxW};
use windows::core::{HSTRING, PCWSTR};

// Reserve lower IDs for standard buttons such as IDOK.
const FIRST_BUTTON: i32 = 100;

pub(crate) fn message_box(
    owner: Option<HWND>,
    text: &str,
    title: &str,
    style: MESSAGEBOX_STYLE,
) -> MESSAGEBOX_RESULT {
    // SAFETY: Windows checks the owner, and the strings live until the call returns.
    unsafe { MessageBoxW(owner, &HSTRING::from(text), &HSTRING::from(title), style) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TaskIcon {
    None,
    Information,
    Warning,
}

pub(crate) fn task_dialog(
    title: &str,
    heading: &str,
    text: &str,
    icon: TaskIcon,
    buttons: &[String],
    #[cfg(all(test, feature = "testing"))] test_button: Option<usize>,
) -> Option<usize> {
    let [title, heading, text] = [title, heading, text].map(HSTRING::from);
    let labels: Vec<HSTRING> = buttons.iter().map(HSTRING::from).collect();
    let buttons: Vec<TASKDIALOG_BUTTON> = labels
        .iter()
        .enumerate()
        .map(|(index, label)| TASKDIALOG_BUTTON {
            nButtonID: FIRST_BUTTON + index as i32,
            pszButtonText: PCWSTR(label.as_ptr()),
        })
        .collect();
    let icon = match icon {
        TaskIcon::None => PCWSTR::null(),
        TaskIcon::Information => TD_INFORMATION_ICON,
        TaskIcon::Warning => TD_WARNING_ICON,
    };
    // TASKDIALOGCONFIG is packed. Avoid references to unaligned fields.
    let config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION,
        pszWindowTitle: PCWSTR(title.as_ptr()),
        Anonymous1: TASKDIALOGCONFIG_0 { pszMainIcon: icon },
        pszMainInstruction: PCWSTR(heading.as_ptr()),
        pszContent: PCWSTR(text.as_ptr()),
        cButtons: buttons.len() as u32,
        pButtons: if buttons.is_empty() {
            std::ptr::null()
        } else {
            buttons.as_ptr()
        },
        nDefaultButton: FIRST_BUTTON,
        #[cfg(all(test, feature = "testing"))]
        pfCallback: Some(super::inspect::click_prompt_button),
        #[cfg(all(test, feature = "testing"))]
        lpCallbackData: test_button.map_or(IDCANCEL.0, |i| buttons[i].nButtonID) as isize,
        ..Default::default()
    };
    let mut pressed = 0;
    // SAFETY: cbSize matches TASKDIALOGCONFIG. The strings and button array live through the modal
    // call and pressed is writable.
    unsafe { TaskDialogIndirect(&raw const config, Some(&raw mut pressed), None, None) }.ok()?;
    usize::try_from(pressed - FIRST_BUTTON)
        .ok()
        .filter(|&index| index < labels.len())
}
