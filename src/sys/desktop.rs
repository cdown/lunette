use std::sync::Once;

use windows::Win32::UI::Input::Ime::ImmDisableIME;

use crate::error::Result;

pub(crate) fn use_test_desktop() -> Result<()> {
    // Avoid starting text services for the test windows.
    static IME: Once = Once::new();
    IME.call_once(|| {
        // SAFETY: u32::MAX selects all threads in this process.
        let _ = unsafe { ImmDisableIME(u32::MAX) };
    });
    greenroom::TestDesktop::shared()?.attach_current_thread()?;
    Ok(())
}
