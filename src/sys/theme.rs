use windows::Win32::Foundation::{COLORREF, ERROR_SUCCESS, HWND, LRESULT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWINDOWATTRIBUTE, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    CreateSolidBrush, FillRect, HBRUSH, HDC, RDW_ALLCHILDREN, RDW_ERASE, RDW_FRAME, RDW_INVALIDATE,
    RedrawWindow, SetBkColor, SetTextColor,
};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW,
};
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::Controls::{
    DrawThemeBackground, GetThemeBackgroundContentRect, GetThemePartSize, HTHEME, OpenThemeData,
    SetWindowTheme, TS_DRAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, SPI_GETHIGHCONTRAST, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};
use windows::core::{BOOL, HSTRING, Owned, PCWSTR, w};

pub(crate) fn is_high_contrast() -> bool {
    let mut contrast = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    // SAFETY: cbSize and the output buffer both match HIGHCONTRASTW.
    let result = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            contrast.cbSize,
            Some((&raw mut contrast).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    result.is_ok() && contrast.dwFlags.contains(HCF_HIGHCONTRASTON)
}

pub(crate) fn is_app_theme_dark() -> bool {
    let mut light = 1u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: The registry names are static and size matches the DWORD output.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut light).cast()),
            Some(&raw mut size),
        )
    };
    read == ERROR_SUCCESS && light == 0
}

pub(crate) fn windows_build() -> u32 {
    let mut text = [0u16; 16];
    let mut size = size_of_val(&text) as u32;
    // SAFETY: The registry names are static and size is the buffer capacity in bytes.
    let read = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"),
            w!("CurrentBuildNumber"),
            RRF_RT_REG_SZ,
            None,
            Some(text.as_mut_ptr().cast()),
            Some(&raw mut size),
        )
    };
    if read != ERROR_SUCCESS {
        return 0;
    }
    let text = String::from_utf16_lossy(&text);
    text.trim_end_matches('\0').parse().unwrap_or(0)
}

// The DWM dark title bar attribute changed ID in build 19041.
pub(crate) fn dark_mode_attribute() -> DWMWINDOWATTRIBUTE {
    if windows_build() >= 19041 {
        DWMWA_USE_IMMERSIVE_DARK_MODE
    } else {
        DWMWINDOWATTRIBUTE(19)
    }
}

pub(crate) fn set_dark_title_bar(hwnd: HWND, dark: bool) {
    let dark = BOOL::from(dark);
    // SAFETY: The attribute expects a BOOL. Pass its address and byte size.
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            dark_mode_attribute(),
            (&raw const dark).cast(),
            size_of::<BOOL>() as u32,
        )
    };
}

pub(crate) struct Brush(Owned<HBRUSH>);

impl Brush {
    pub(crate) fn solid(colour: u32) -> Self {
        // SAFETY: A COLORREF is passed by value.
        let brush = unsafe { CreateSolidBrush(COLORREF(colour)) };
        // SAFETY: CreateSolidBrush returns an owned brush.
        Self(unsafe { Owned::new(brush) })
    }

    pub(crate) fn fill(&self, dc: HDC, rect: RECT) {
        // SAFETY: The brush and rectangle live through FillRect. GDI validates the DC.
        unsafe { FillRect(dc, &raw const rect, *self.0) };
    }
}

pub(crate) struct ButtonTheme(Owned<HTHEME>);

impl ButtonTheme {
    pub(crate) fn open(hwnd: HWND) -> Option<Self> {
        // SAFETY: Windows checks the window handle, and the class name is static.
        let theme = unsafe { OpenThemeData(Some(hwnd), w!("Button")) };
        // SAFETY: OpenThemeData returned a non-null handle owned by this wrapper.
        (!theme.is_invalid()).then(|| Self(unsafe { Owned::new(theme) }))
    }

    pub(crate) fn size(&self, part: i32, state: i32) -> SIZE {
        // SAFETY: self owns the theme handle.
        unsafe { GetThemePartSize(*self.0, None, part, state, None, TS_DRAW) }
            .unwrap_or(SIZE { cx: 13, cy: 13 })
    }

    pub(crate) fn draw(&self, dc: HDC, part: i32, state: i32, rect: RECT) {
        // SAFETY: self owns the theme handle and GDI validates the DC.
        let _ = unsafe { DrawThemeBackground(*self.0, dc, part, state, &raw const rect, None) };
    }

    pub(crate) fn content_rect(&self, dc: HDC, part: i32, state: i32, rect: RECT) -> RECT {
        // SAFETY: self owns the theme handle and GDI validates the DC.
        unsafe { GetThemeBackgroundContentRect(*self.0, Some(dc), part, state, &raw const rect) }
            .unwrap_or(rect)
    }
}

pub(crate) fn erase_background(hwnd: HWND, dc: WPARAM, brush: &Brush) {
    let mut rect = RECT::default();
    // SAFETY: rect is writable RECT storage. Windows validates the HWND.
    let _ = unsafe { GetClientRect(hwnd, &raw mut rect) };
    brush.fill(HDC(dc.0 as *mut _), rect);
}

pub(crate) fn set_dc_colours(dc: WPARAM, text: u32, background: u32, brush: &Brush) -> LRESULT {
    let dc = HDC(dc.0 as *mut _);
    // SAFETY: GDI checks the DC.
    unsafe { SetTextColor(dc, COLORREF(text)) };
    // SAFETY: GDI checks the DC.
    unsafe { SetBkColor(dc, COLORREF(background)) };
    LRESULT(brush.0.0 as isize)
}

pub(crate) fn set_control_theme(hwnd: HWND, name: Option<&str>) {
    let name = name.map(HSTRING::from);
    let name = name
        .as_ref()
        .map_or(PCWSTR::null(), |name| PCWSTR(name.as_ptr()));
    // SAFETY: Windows checks the window handle, and the name lives until the call returns.
    let _ = unsafe { SetWindowTheme(hwnd, name, PCWSTR::null()) };
}

pub(crate) fn redraw(hwnd: HWND) {
    // SAFETY: Windows checks the window handle.
    let _ = unsafe {
        RedrawWindow(
            Some(hwnd),
            None,
            None,
            RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN,
        )
    };
}
