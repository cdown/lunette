use windows::Win32::Foundation::HANDLE;
use windows::core::Owned;

use crate::sys;

/// The result of trying to reserve an application name with [`Instance::claim`].
#[must_use]
pub enum InstanceClaim {
    /// This process acquired the name. Pass the [`Instance`] to
    /// [`WindowBuilder::single_instance`](crate::WindowBuilder::single_instance) when creating the
    /// window.
    Acquired(Instance),
    /// The name couldn't be acquired. Use [`ExistingInstance::post_request`] to try to contact the
    /// existing instance.
    Unavailable(ExistingInstance),
}

/// A claim on an application name in the current Windows session. Dropping the handle releases the
/// claim.
pub struct Instance {
    name: String,
    _mutex: Owned<HANDLE>,
}

/// A destination for requests to an instance using the same application name.
pub struct ExistingInstance {
    name: String,
}

impl Instance {
    /// Reserve `name` before creating the application window. Use the same unique name on each
    /// launch.
    ///
    /// Returns [`InstanceClaim::Acquired`] on success. [`InstanceClaim::Unavailable`] also covers
    /// failure to create the named mutex, so a second instance may be unable to contact the first.
    pub fn claim(name: impl Into<String>) -> InstanceClaim {
        let name = name.into();
        match sys::instance::claim(&name) {
            Some(mutex) => InstanceClaim::Acquired(Instance {
                name,
                _mutex: mutex,
            }),
            None => InstanceClaim::Unavailable(ExistingInstance { name }),
        }
    }

    pub(crate) fn window_class_name(&self) -> &str {
        &self.name
    }
}

impl ExistingInstance {
    /// Post an application-defined `code` to the existing window and allow its process to take
    /// foreground focus. [`WindowBuilder::single_instance`](crate::WindowBuilder::single_instance)
    /// supplies the handler.
    ///
    /// Returns `true` once the request is queued, without waiting for a reply. Returns `false` if
    /// lookup or posting fails, eg. while the first instance is still creating its window.
    pub fn post_request(&self, code: u32) -> bool {
        sys::instance::post_request(&self.name, code)
    }
}
