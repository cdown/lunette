use windows::Win32::Foundation::{RECT, SIZE};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateFontIndirectW, DRAW_TEXT_FORMAT, DT_CALCRECT, DT_SINGLELINE,
    DT_WORDBREAK, DeleteDC, DeleteObject, DrawTextW, GetTextExtentPoint32W, GetTextMetricsW, HDC,
    HFONT, HGDIOBJ, LOGFONTW, SelectObject, TEXTMETRICW,
};
use windows::Win32::UI::HiDpi::SystemParametersInfoForDpi;
use windows::Win32::UI::WindowsAndMessaging::{NONCLIENTMETRICSW, SPI_GETNONCLIENTMETRICS};

use crate::layout::Size;

pub(crate) struct Font {
    handle: HFONT,
    dc: HDC,
    previous: HGDIOBJ,
    dpi: u32,
    logical: LOGFONTW,
    line_height: i32,
    char_width: i32,
}

impl Font {
    pub(crate) fn message_box(dpi: u32) -> Self {
        Self::system(dpi, |metrics| &metrics.lfMessageFont)
    }

    pub(crate) fn caption(dpi: u32) -> Self {
        Self::system(dpi, |metrics| &metrics.lfCaptionFont)
    }

    fn system(dpi: u32, select_font: fn(&NONCLIENTMETRICSW) -> &LOGFONTW) -> Self {
        let mut metrics = NONCLIENTMETRICSW {
            cbSize: size_of::<NONCLIENTMETRICSW>() as u32,
            ..Default::default()
        };
        // SAFETY: cbSize and the output buffer both match NONCLIENTMETRICSW.
        let _ = unsafe {
            SystemParametersInfoForDpi(
                SPI_GETNONCLIENTMETRICS.0,
                metrics.cbSize,
                Some((&raw mut metrics).cast()),
                0,
                dpi,
            )
        };
        let logical = *select_font(&metrics);
        // SAFETY: logical is initialised even if the system font query failed.
        let handle = unsafe { CreateFontIndirectW(&raw const logical) };
        // SAFETY: A null source creates a screen-compatible DC owned by Font.
        let dc = unsafe { CreateCompatibleDC(None) };
        // SAFETY: GDI validates the handles. Drop restores the previous font.
        let previous = unsafe { SelectObject(dc, handle.into()) };
        let mut text = TEXTMETRICW::default();
        // SAFETY: text is writable TEXTMETRICW storage and the DC is still live.
        let _ = unsafe { GetTextMetricsW(dc, &raw mut text) };
        let mut font = Self {
            handle,
            dc,
            previous,
            dpi,
            logical,
            line_height: text.tmHeight,
            char_width: 0,
        };
        // Match the rounding used for Windows dialog units.
        let width = font
            .extent("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz")
            .cx;
        font.char_width = (width / 26 + 1) / 2;
        font
    }

    pub(crate) fn handle(&self) -> HFONT {
        self.handle
    }

    pub(crate) fn dpi(&self) -> u32 {
        self.dpi
    }

    pub(crate) fn same_as(&self, other: &Self) -> bool {
        let (a, b) = (&self.logical, &other.logical);
        self.dpi == other.dpi
            && a.lfHeight == b.lfHeight
            && a.lfWeight == b.lfWeight
            && a.lfItalic == b.lfItalic
            && a.lfCharSet == b.lfCharSet
            && a.lfQuality == b.lfQuality
            && a.lfFaceName == b.lfFaceName
    }

    pub(crate) fn px(&self, dips: i32) -> i32 {
        (i64::from(dips) * i64::from(self.dpi) + 48).div_euclid(96) as i32
    }

    pub(crate) fn measure_text(&self, text: &str) -> Size {
        if text.is_empty() {
            return Size {
                width: 0,
                height: self.line_height,
            };
        }
        self.measure(text, 0, DT_SINGLELINE)
    }

    pub(crate) fn measure_wrapped_text(&self, text: &str, width: i32) -> Size {
        self.measure(text, width, DT_WORDBREAK)
    }

    pub(crate) fn line_height(&self) -> i32 {
        self.line_height
    }

    pub(crate) fn char_width(&self) -> i32 {
        self.char_width
    }

    fn extent(&self, text: &str) -> SIZE {
        let text: Vec<u16> = text.encode_utf16().collect();
        let mut size = SIZE::default();
        // SAFETY: Font owns the DC. The slice supplies the UTF-16 length and size is writable.
        let _ = unsafe { GetTextExtentPoint32W(self.dc, &text, &raw mut size) };
        size
    }

    // DrawTextW treats & as a mnemonic prefix and && as a literal ampersand.
    fn measure(&self, text: &str, width: i32, format: DRAW_TEXT_FORMAT) -> Size {
        let mut text: Vec<u16> = text.encode_utf16().collect();
        let mut rect = RECT {
            right: width,
            ..RECT::default()
        };
        // SAFETY: Font owns the DC. DrawTextW gets a mutable UTF-16 slice and a writable RECT.
        unsafe { DrawTextW(self.dc, &mut text, &raw mut rect, format | DT_CALCRECT) };
        Size {
            width: rect.right - rect.left,
            height: rect.bottom - rect.top,
        }
    }
}

impl Drop for Font {
    fn drop(&mut self) {
        // SAFETY: Restore the original object while the DC and font are still live.
        unsafe { SelectObject(self.dc, self.previous) };
        // SAFETY: Font owns this memory DC.
        let _ = unsafe { DeleteDC(self.dc) };
        // SAFETY: The owned font is no longer selected into the DC.
        let _ = unsafe { DeleteObject(self.handle.into()) };
    }
}

#[cfg(test)]
mod tests {
    use super::Font;

    #[test]
    fn mnemonic_prefix_width() {
        let font = Font::message_box(96);
        let width = |text| font.measure_text(text).width;
        assert_eq!(width("&File"), width("File"));
        assert!(width("Save && quit") > width("Save & quit"));
    }
}
