use std::path::PathBuf;

use crate::sys;
use crate::sys::icon::IconPair;

/// The source of a [window icon](crate::WindowBuilder::icon). lunette loads the small and large
/// icons when creating the window and reloads them when the DPI changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Icon(Source);

#[derive(Clone, Debug, PartialEq, Eq)]
enum Source {
    Resource(u16),
    File(PathBuf, u32),
}

impl Icon {
    /// Select an icon resource in the current executable by ID, eg. `Icon::from_resource(1)` for `1
    /// ICON "app.ico"`.
    pub fn from_resource(id: u16) -> Self {
        Self(Source::Resource(id))
    }

    /// Select an icon from an executable or DLL by zero-based index. The file is read when the
    /// window loads its icons, so keep it available for DPI changes.
    pub fn from_file(path: impl Into<PathBuf>, index: u32) -> Self {
        Self(Source::File(path.into(), index))
    }

    pub(crate) fn load(&self, dpi: u32) -> Option<IconPair> {
        match &self.0 {
            Source::Resource(id) => sys::icon::resource(*id, dpi),
            Source::File(path, index) => sys::icon::file(path, *index, dpi),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Icon;

    #[test]
    fn load_icon_from_renamed_executable() -> Result<(), Box<dyn std::error::Error>> {
        let system = std::env::var("SystemRoot")?;
        let renamed = std::env::temp_dir().join(format!("lunette-{}.backup", std::process::id()));
        std::fs::copy(format!(r"{system}\System32\notepad.exe"), &renamed)?;
        let icon = Icon::from_file(&renamed, 0).load(96);
        std::fs::remove_file(&renamed)?;
        assert!(icon.is_some(), "failed to load the icon from {renamed:?}");
        assert!(Icon::from_file(renamed, 0).load(96).is_none());
        Ok(())
    }
}
