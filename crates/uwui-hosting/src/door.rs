//! The one way to the queue, which the host holds.

use std::fmt;

/// The number of a submission at a [door](Door): the first is 1, each next one more. 0, the default, is
/// before the first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Submission(pub u64);

/// A `VkCommandBuffer`, primary, whose recording is ended, of a pool of the guest's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CommandBuffer(pub u64);

/// The way to the queue that the guest has, for its own work alone. Some drivers give one queue for all,
/// which one thread at a time may use, so the host keeps it and its lock.
///
/// What a door does, which each implementation owes:
///
/// - **Its lock is held during the driver's call alone,** so that the host's own submissions wait for
///   nothing else.
/// - **It never holds work back,** and it never panics.
/// - **After each submission, it signals its number** on a timeline semaphore of its own. It may put work
///   of the host's before and after, to time the guest's, and signal there what wakes the host's loop,
///   which polls nothing at rest.
/// - **Closed, it refuses everything:** a guest that was given up cannot come back and draw.
pub trait Door: fmt::Debug + Send + Sync {
    /// Gives `commands` to the queue, in one submission, after all that it was given before. The guest
    /// waits on nothing and signals nothing: what its images need is told by the order and by its own
    /// barriers.
    ///
    /// The number is given once the driver took the work.
    ///
    /// # Errors
    ///
    /// A [`Refusal`]: nothing was submitted, and the last number did not move.
    fn submit(&self, commands: &[CommandBuffer]) -> Result<Submission, Refusal>;

    /// The number of the last submission that the driver took, 0 before the first.
    fn last(&self) -> Submission;

    /// Whether the GPU has finished the submission `number` and all those before it, so that what they
    /// used may be changed or dropped. On a lost device it always is: the GPU uses nothing any more.
    ///
    /// It never waits, and answers on a closed door too.
    fn reached(&self, number: Submission) -> bool;
}

/// Why a door took nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Refusal {
    /// The host closed it: it gave this guest up, or took the device back.
    Closed,
    /// `VK_ERROR_DEVICE_LOST`.
    DeviceLost,
    /// `VK_ERROR_OUT_OF_DEVICE_MEMORY` or `VK_ERROR_OUT_OF_HOST_MEMORY`.
    OutOfMemory,
    /// The driver refused for another reason, with Vulkan's number for it.
    Driver(i32),
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Closed => write!(f, "the host closed its door to the GPU's queue"),
            Self::DeviceLost => write!(f, "the GPU's device is lost"),
            Self::OutOfMemory => write!(f, "the GPU's driver lacks memory for a submission"),
            Self::Driver(result) => write!(
                f,
                "the GPU's driver refused a submission: VkResult {result}"
            ),
        }
    }
}

impl std::error::Error for Refusal {}
