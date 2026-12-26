use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::UI::Controls::{
    ICC_BAR_CLASSES, ICC_LISTVIEW_CLASSES, ICC_STANDARD_CLASSES, ICC_UPDOWN_CLASS,
    INITCOMMONCONTROLSEX, InitCommonControlsEx,
};
use windows::core::{s, w};

pub(crate) fn init() {
    let classes = INITCOMMONCONTROLSEX {
        dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_STANDARD_CLASSES | ICC_BAR_CLASSES | ICC_LISTVIEW_CLASSES | ICC_UPDOWN_CLASS,
    };
    // SAFETY: dwSize matches INITCOMMONCONTROLSEX and the flags are initialised.
    let _ = unsafe { InitCommonControlsEx(&raw const classes) };
}

pub(crate) fn is_v6() -> bool {
    // SAFETY: The name is static.
    let Ok(module) = (unsafe { GetModuleHandleW(w!("comctl32.dll")) }) else {
        return false;
    };
    // TaskDialogIndirect is only exported by comctl32 v6.
    // SAFETY: comctl32 is linked for the process lifetime. We only test for the symbol.
    unsafe { GetProcAddress(module, s!("TaskDialogIndirect")) }.is_some()
}
