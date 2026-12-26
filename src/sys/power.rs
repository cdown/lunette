use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::System::Power::{HPOWERNOTIFY, RegisterPowerSettingNotification};
use windows::Win32::System::SystemServices::GUID_ACTIVE_POWERSCHEME;
use windows::Win32::UI::WindowsAndMessaging::DEVICE_NOTIFY_WINDOW_HANDLE;
use windows::core::Owned;

// Dropping the registration stops WM_POWERBROADCAST notifications for this power setting.
pub(crate) fn subscribe_plan_changes(hwnd: HWND) -> Option<Owned<HPOWERNOTIFY>> {
    // SAFETY: Windows checks the window handle, and the GUID is static.
    let registration = unsafe {
        RegisterPowerSettingNotification(
            HANDLE(hwnd.0),
            &GUID_ACTIVE_POWERSCHEME,
            DEVICE_NOTIFY_WINDOW_HANDLE,
        )
    }
    .ok()?;
    // SAFETY: RegisterPowerSettingNotification returned a new registration.
    Some(unsafe { Owned::new(registration) })
}
