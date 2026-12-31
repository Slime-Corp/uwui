#![doc = include_str!("../README.md")]
// A public enumeration may gain cases without breaking a program; one closed by nature says why it is
// not marked (docs/rules/errors.md).
#![warn(clippy::exhaustive_enums)]

mod device;
mod door;
mod guest;
mod image;
mod standing;

pub mod cases;
pub mod stand_in;
pub mod watch;

pub use device::{
    ApiVersion, GetInstanceProcAddr, GpuHalf, Lacking, LentGpu, Name, Needs, TurnedOn,
};
pub use door::{CommandBuffer, Door, Refusal, Submission};
pub use guest::{
    Answer, Effects, Fault, Frame, Guest, Layout, Next, Prepared, Target, TargetId, check_answer,
};
pub use image::{Alpha, Contents, Format, ImageNeeds, ImageSet, LentImage, Size};
pub use standing::{GRANT_DELAY, Standing};
