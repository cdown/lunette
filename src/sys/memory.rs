use windows::Win32::System::Memory::{
    SETPROCESSWORKINGSETSIZEEX_FLAGS, SetProcessWorkingSetSizeEx,
};
use windows::Win32::System::Threading::GetCurrentProcess;

pub(crate) fn trim() {
    // SAFETY: GetCurrentProcess returns a pseudo-handle valid for this process.
    let process = unsafe { GetCurrentProcess() };
    // SAFETY: The process handle is valid. Passing -1 for both limits requests a working set trim.
    let _ = unsafe {
        SetProcessWorkingSetSizeEx(
            process,
            usize::MAX,
            usize::MAX,
            SETPROCESSWORKINGSETSIZEEX_FLAGS(0),
        )
    };
}
