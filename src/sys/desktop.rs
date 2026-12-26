use std::sync::OnceLock;

use windows::Win32::Foundation::GENERIC_ALL;
use windows::Win32::System::StationsAndDesktops::{
    CreateDesktopW, DESKTOP_CONTROL_FLAGS, GetThreadDesktop, HDESK, SetThreadDesktop,
};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::Ime::ImmDisableIME;
use windows::core::HSTRING;

use crate::error::Result;

// SetThreadDesktop must run before this thread creates any windows. Disable IME process-wide to
// avoid a delay starting text services on the test desktop.
pub(crate) fn use_test_desktop() -> Result<()> {
    // HDESK is not Sync. All test threads share this process-lifetime handle.
    static DESKTOP: OnceLock<std::result::Result<usize, crate::Error>> = OnceLock::new();
    let desktop = DESKTOP.get_or_init(|| {
        // SAFETY: u32::MAX selects all threads in this process.
        let _ = unsafe { ImmDisableIME(u32::MAX) };
        let name = HSTRING::from(format!("lunette-{}", std::process::id()));
        // SAFETY: The name lives until the call returns. The desktop is never closed.
        let desktop = unsafe {
            CreateDesktopW(
                &name,
                None,
                None,
                DESKTOP_CONTROL_FLAGS(0),
                GENERIC_ALL.0,
                None,
            )
        }?;
        Ok(desktop.0 as usize)
    });
    let desktop = HDESK(desktop.clone()? as *mut _);
    // SAFETY: The calling thread always has a thread ID.
    let thread = unsafe { GetCurrentThreadId() };
    // The test runner may reuse a thread.
    // SAFETY: The ID belongs to the calling thread. GetThreadDesktop returns a borrowed handle.
    if unsafe { GetThreadDesktop(thread) }.is_ok_and(|current| current == desktop) {
        return Ok(());
    }
    // SAFETY: DESKTOP retains the handle for the process lifetime.
    unsafe { SetThreadDesktop(desktop) }?;
    Ok(())
}
