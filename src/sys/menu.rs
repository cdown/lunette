use windows::Win32::Foundation::HWND;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetSystemMetrics, MF_STRING, SM_MENUDROPALIGNMENT,
    SetForegroundWindow, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD,
    TPM_RIGHTALIGN, TPM_RIGHTBUTTON, TrackPopupMenuEx,
};
use windows::core::{HSTRING, PCSTR, w};

pub(crate) fn popup(hwnd: HWND, items: &[String], x: i32, y: i32, dark: bool) -> Option<usize> {
    set_menu_theme(dark);
    // SAFETY: CreatePopupMenu returns an owned handle, released with DestroyMenu below.
    let menu = unsafe { CreatePopupMenu() }.ok()?;
    for (index, item) in items.iter().enumerate() {
        // SAFETY: The menu is live and MF_STRING copies the NUL-terminated label.
        let _ = unsafe { AppendMenuW(menu, MF_STRING, index + 1, &HSTRING::from(item)) };
    }
    // The tray menu needs a foreground owner to dismiss on an outside click.
    // SAFETY: Windows checks the window handle.
    let _ = unsafe { SetForegroundWindow(hwnd) };
    // SAFETY: SM_MENUDROPALIGNMENT is a valid metric index.
    let align = if unsafe { GetSystemMetrics(SM_MENUDROPALIGNMENT) } != 0 {
        TPM_RIGHTALIGN
    } else {
        TPM_LEFTALIGN
    };
    let flags = TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY | TPM_BOTTOMALIGN | align;
    // SAFETY: The menu is live for the modal call. Windows validates the owner HWND.
    let selected = unsafe { TrackPopupMenuEx(menu, flags.0, x, y, hwnd, None) }.0 as usize;
    // SAFETY: TrackPopupMenuEx has returned and we own the menu.
    let _ = unsafe { DestroyMenu(menu) };
    // Post WM_NULL or the next menu may close immediately.
    super::window::wake_message_loop(hwnd);
    selected.checked_sub(1)
}

// Menu theming is process-wide. The uxtheme ordinals are undocumented and ordinal 135 had a
// different signature before build 18362.
fn set_menu_theme(dark: bool) {
    if super::theme::windows_build() < 18362 {
        return;
    }
    // SAFETY: The name is static.
    let Ok(uxtheme) = (unsafe { GetModuleHandleW(w!("uxtheme.dll")) }) else {
        return;
    };
    // SAFETY: The import table keeps uxtheme loaded. A zero high word selects an ordinal.
    let set_preferred_app_mode = unsafe { GetProcAddress(uxtheme, PCSTR(135 as *const u8)) };
    // SAFETY: The same module lifetime and ordinal encoding apply here.
    let flush_menu_themes = unsafe { GetProcAddress(uxtheme, PCSTR(136 as *const u8)) };
    let (Some(set_preferred_app_mode), Some(flush_menu_themes)) =
        (set_preferred_app_mode, flush_menu_themes)
    else {
        return;
    };
    // PreferredAppMode values for ForceDark and ForceLight.
    let mode = if dark { 2 } else { 3 };
    // SAFETY: Since build 18362 this is `PreferredAppMode SetPreferredAppMode(PreferredAppMode)`,
    // where PreferredAppMode is an enum the size of an int.
    let set_preferred_app_mode: unsafe extern "system" fn(i32) -> i32 =
        unsafe { std::mem::transmute(set_preferred_app_mode) };
    // SAFETY: Since build 18362 this is `void FlushMenuThemes(void)`.
    let flush_menu_themes: unsafe extern "system" fn() =
        unsafe { std::mem::transmute(flush_menu_themes) };
    // SAFETY: Both mode values are valid PreferredAppMode variants.
    unsafe { set_preferred_app_mode(mode) };
    // SAFETY: The resolved FlushMenuThemes entry point is still loaded.
    unsafe { flush_menu_themes() };
}
