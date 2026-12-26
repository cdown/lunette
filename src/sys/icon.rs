use std::path::Path;

use windows::Win32::Foundation::HWND;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::LoadIconWithScaleDown;
use windows::Win32::UI::Shell::SHDefExtractIconW;
use windows::Win32::UI::WindowsAndMessaging::{
    HICON, ICON_BIG, ICON_SMALL, SM_CXICON, SM_CXSMICON, WM_SETICON,
};
use windows::core::{HSTRING, Owned, PCWSTR};

use crate::sys::send::send;
use crate::sys::window::metric;

#[derive(Default)]
pub(crate) struct IconPair {
    pub(crate) big: Owned<HICON>,
    pub(crate) small: Owned<HICON>,
}

pub(crate) fn resource(id: u16, dpi: u32) -> Option<IconPair> {
    // SAFETY: NULL requests the current executable without incrementing its reference count.
    let module = unsafe { GetModuleHandleW(None) }.ok()?;
    let load = |size: i32| {
        let name = PCWSTR(usize::from(id) as *const u16);
        // SAFETY: A zero high word encodes an integer resource ID.
        let icon = unsafe { LoadIconWithScaleDown(Some(module.into()), name, size, size) }.ok()?;
        // SAFETY: LoadIconWithScaleDown returns an owned HICON.
        Some(unsafe { Owned::new(icon) })
    };
    Some(IconPair {
        big: load(metric(SM_CXICON, dpi))?,
        small: load(metric(SM_CXSMICON, dpi))?,
    })
}

pub(crate) fn file(path: &Path, index: u32, dpi: u32) -> Option<IconPair> {
    let mut icons = IconPair::default();
    // SHDefExtractIconW packs the large and small sizes into the low and high words.
    let sizes = (metric(SM_CXSMICON, dpi) as u32) << 16 | metric(SM_CXICON, dpi) as u32;
    // SAFETY: The path lives through the call and the two HICON outputs are disjoint.
    unsafe {
        SHDefExtractIconW(
            &HSTRING::from(path),
            index as i32,
            0,
            Some(&raw mut *icons.big),
            Some(&raw mut *icons.small),
            sizes,
        )
    }
    .ok()
    .ok()?;
    (!icons.big.is_invalid() && !icons.small.is_invalid()).then_some(icons)
}

pub(crate) fn set(hwnd: HWND, icons: &IconPair) {
    for (size, icon) in [(ICON_BIG, &icons.big), (ICON_SMALL, &icons.small)] {
        send(hwnd, WM_SETICON, size as usize, icon.0 as isize);
    }
}
