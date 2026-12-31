//! The device that the host lends, and the names that the guest asks of it.

use std::ffi::{c_char, c_void};
use std::fmt;
use std::sync::Arc;

use crate::door::Door;

/// `vkGetInstanceProcAddr`, by which every other function of Vulkan's is found.
pub type GetInstanceProcAddr = unsafe extern "system" fn(
    instance: *mut c_void,
    name: *const c_char,
) -> Option<unsafe extern "system" fn()>;

/// Which GPU half a target is drawn with: all that the guest holds on one device.
///
/// Version 1 has one alone, [`GpuHalf::FIRST`]. Each target names its own all the same, so that a second
/// GPU changes no call.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GpuHalf(pub u32);

impl GpuHalf {
    /// The one GPU half of version 1.
    pub const FIRST: Self = Self(0);
}

/// A version of Vulkan's interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ApiVersion {
    /// 1, in Vulkan 1.3.
    pub major: u32,
    /// 3, in Vulkan 1.3.
    pub minor: u32,
}

impl fmt::Display for ApiVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Vulkan {}.{}", self.major, self.minor)
    }
}

/// What is turned on, on an instance or a device, by the name that Vulkan's specification gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Name {
    /// An extension of the instance's, `VK_KHR_surface`.
    InstanceExtension(&'static str),
    /// An extension of the device's, `VK_EXT_robustness2`.
    DeviceExtension(&'static str),
    /// A feature of the device's, by its field: `timelineSemaphore`.
    Feature(&'static str),
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InstanceExtension(name) => write!(f, "the instance's extension {name}"),
            Self::DeviceExtension(name) => write!(f, "the device's extension {name}"),
            Self::Feature(name) => write!(f, "the feature {name}"),
        }
    }
}

/// What the guest asks of the device, published before the host makes it ([`Guest::needs`](crate::Guest::needs)).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Needs {
    /// The version of Vulkan that the instance and the device are of at least.
    pub version: ApiVersion,
    /// Without one of these, the guest does not draw.
    pub required: Vec<Name>,
    /// Turned on wherever the GPU offers them.
    pub wanted: Vec<Name>,
}

impl Needs {
    /// What the host turns on for the guest, on a GPU that offers `offered`: all that is required, and
    /// what is wanted that is there. The host adds what it needs itself.
    ///
    /// # Errors
    ///
    /// [`Lacking`], with each name that is required and not offered: the host goes on without hosted
    /// interfaces.
    pub fn turned_on(&self, offered: &TurnedOn) -> Result<TurnedOn, Lacking> {
        self.check(offered)?;
        let wanted = self
            .wanted
            .iter()
            .filter(|name| offered.names.contains(name));
        Ok(TurnedOn {
            version: offered.version,
            names: self.required.iter().chain(wanted).copied().collect(),
        })
    }

    /// Whether `on` holds all that is required.
    ///
    /// # Errors
    ///
    /// [`Lacking`], with each name that it does not hold.
    pub fn check(&self, on: &TurnedOn) -> Result<(), Lacking> {
        let lacking = Lacking {
            version: (on.version < self.version).then_some(self.version),
            names: self
                .required
                .iter()
                .filter(|name| !on.names.contains(name))
                .copied()
                .collect(),
        };
        if lacking.version.is_none() && lacking.names.is_empty() {
            Ok(())
        } else {
            Err(lacking)
        }
    }
}

/// What a GPU offers, or what is turned on on its device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnedOn {
    /// The version of Vulkan, the lower of the instance's and the device's.
    pub version: ApiVersion,
    /// The extensions and the features.
    pub names: Vec<Name>,
}

/// What the guest requires and the device lacks, by its names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lacking {
    /// The version required, if the device's is older.
    pub version: Option<ApiVersion>,
    /// The extensions and the features.
    pub names: Vec<Name>,
}

impl fmt::Display for Lacking {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the GPU's device lacks what uwui requires:")?;
        let mut before = " ";
        if let Some(version) = self.version {
            write!(f, "{before}{version}")?;
            before = ", ";
        }
        for name in &self.names {
            write!(f, "{before}{name}")?;
            before = ", ";
        }
        Ok(())
    }
}

impl std::error::Error for Lacking {}

/// The device that the host lends, by Vulkan's raw handles, and the door to its queue.
///
/// The handles stay the host's, and live until [`Guest::release`](crate::Guest::release) returns. The
/// guest makes objects on the device, records, and submits through [`door`](Self::door) alone: it never
/// asks the device for its queue, sets nothing on it, and never waits for it to be idle.
#[derive(Clone, Debug)]
pub struct LentGpu {
    /// How Vulkan's functions are found: the library's own, or the host's, which may put functions of
    /// its own in the place of some, as a test that refuses memory does.
    pub get_instance_proc_addr: GetInstanceProcAddr,
    /// The `VkInstance`.
    pub instance: u64,
    /// The `VkPhysicalDevice`.
    pub physical_device: u64,
    /// The `VkDevice`.
    pub device: u64,
    /// The family of the queue behind the door, for the guest's pools of command buffers.
    pub queue_family: u32,
    /// What is turned on, the host's own needs included.
    pub turned_on: TurnedOn,
    /// The one way to the queue. Each lending has a door of its own, whose numbers start again.
    pub door: Arc<dyn Door>,
}
