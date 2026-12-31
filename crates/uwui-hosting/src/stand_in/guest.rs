//! The stand-in for uwui.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use uwui_types::time::Instant;

use super::gpu::DEVICE;
use crate::cases::{Act, Choice, Failure, GuestInCase, Held, HeldObject, Moment};
use crate::device::{ApiVersion, GpuHalf, LentGpu, Name, Needs};
use crate::door::{CommandBuffer, Submission};
use crate::guest::{Answer, Fault, Frame, Guest, Layout, Next, Prepared, Target, TargetId};
use crate::image::{Format, ImageNeeds, ImageSet};

/// The pieces in which a target is prepared.
const PIECES: usize = 2;
/// The command buffer of every frame, which names nothing.
const COMMANDS: CommandBuffer = CommandBuffer(DEVICE);

/// A guest that draws nothing, and keeps the contract as uwui does: it holds objects that are only
/// counted, submits commands that name nothing, and fails when a case tells it to.
#[derive(Debug)]
pub struct StandInGuest {
    memory: Memory,
    gpu: Option<Half>,
    interfaces: BTreeMap<TargetId, Interface>,
}

/// The GPU half: all of it goes at a release.
#[derive(Debug)]
struct Half {
    lent: LentGpu,
    _shared: [HeldObject; 2],
    targets: BTreeMap<TargetId, OnGpu>,
}

/// What the GPU half holds for a target.
#[derive(Debug, Default)]
struct OnGpu {
    pieces: Vec<HeldObject>,
    set: Option<ImageSet>,
    views: BTreeMap<u64, HeldObject>,
}

/// An interface, which holds nothing of the GPU's.
#[derive(Debug)]
struct Interface {
    /// Its items, by the numbers that they keep.
    items: Vec<u64>,
    /// The place of the chosen one.
    chosen: usize,
    layout: Layout,
    changed: bool,
    asks: bool,
    moves: bool,
    draws_at: Option<Instant>,
    /// How it is to fail, each once.
    fails: Vec<(Failure, Moment)>,
}

/// The device's memory, which may lack.
#[derive(Debug)]
struct Memory {
    held: Held,
    /// How many allocations come before those refused, and how many are.
    refused: Option<(u32, u32)>,
}

impl Memory {
    fn allocate(&mut self) -> Result<HeldObject, Fault> {
        match &mut self.refused {
            Some((0, times)) if *times > 0 => {
                *times -= 1;
                return Err(Fault::OutOfMemory);
            }
            Some((skipped, _)) if *skipped > 0 => *skipped -= 1,
            _ => {}
        }
        Ok(self.held.one())
    }
}

impl Interface {
    /// Fails as it was told, if this is the moment. Gives whether it leaves its submission out.
    fn may_fail(&mut self, now: Moment) -> Result<bool, Fault> {
        let Some(place) = self.fails.iter().position(|(_, moment)| *moment == now) else {
            return Ok(false);
        };
        match self.fails.remove(place) {
            (Failure::Panic, _) => panic!("the stand-in was told to panic"),
            (Failure::Fault(fault), _) => Err(fault),
            (Failure::Swallow, _) => Ok(true),
            (Failure::Stall(gate), _) => {
                gate.wait();
                Ok(false)
            }
        }
    }
}

impl StandInGuest {
    fn interface(&mut self, target: Target) -> &mut Interface {
        self.interfaces
            .get_mut(&target.id)
            .expect("the host calls for an interface that is open")
    }
}

impl Guest for StandInGuest {
    fn needs() -> Needs {
        Needs {
            version: ApiVersion { major: 1, minor: 1 },
            required: vec![Name::DeviceExtension("VK_KHR_image_format_list")],
            wanted: vec![Name::Feature("samplerAnisotropy")],
        }
    }

    fn image_needs(format: Format) -> ImageNeeds {
        ImageNeeds {
            // `VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT`.
            usage: 0x10,
            flags: 0,
            view_formats: vec![match format {
                Format::Rgba8 => 37,
                Format::Bgra8 => 44,
            }],
        }
    }

    fn lend(&mut self, _half: GpuHalf, gpu: LentGpu) -> Result<(), Fault> {
        if gpu.device != DEVICE {
            return Err(Fault::Driver(
                "the stand-in draws on no real device".to_owned(),
            ));
        }
        Self::needs().check(&gpu.turned_on)?;
        self.gpu = Some(Half {
            lent: gpu,
            _shared: [self.memory.allocate()?, self.memory.allocate()?],
            targets: BTreeMap::new(),
        });
        Ok(())
    }

    fn prepare(&mut self, target: Target) -> Result<Prepared, Fault> {
        self.interface(target).may_fail(Moment::AsItPrepares)?;
        let half = self.gpu.as_mut().expect("the host lent the device");
        let on_gpu = half.targets.entry(target.id).or_default();
        if on_gpu.pieces.len() == PIECES {
            return Ok(Prepared::Ready);
        }
        on_gpu.pieces.push(self.memory.allocate()?);
        // Each piece is given to the GPU, as an atlas is.
        half.lent.door.submit(&[COMMANDS])?;
        Ok(Prepared::More)
    }

    fn next(&mut self, target: Target) -> Next {
        let interface = self.interface(target);
        if interface.changed || interface.asks || interface.moves {
            return Next::Now;
        }
        interface.draws_at.map_or(Next::Never, Next::At)
    }

    fn draw(&mut self, target: Target, frame: &Frame) -> Result<Answer, Fault> {
        let interface = self
            .interfaces
            .get_mut(&target.id)
            .expect("the interface is open");
        let half = self.gpu.as_mut().expect("the host lent the device");
        let on_gpu = half.targets.entry(target.id).or_default();
        let new_set = on_gpu.set != Some(frame.image.set);
        if new_set {
            on_gpu.views.clear();
        }
        let due = interface.draws_at.is_some_and(|at| at <= frame.shows_at);
        if !(new_set || interface.changed || interface.moves || due) {
            interface.asks = false;
            return Ok(Answer::Unchanged);
        }
        if let Entry::Vacant(view) = on_gpu.views.entry(frame.image.image) {
            view.insert(self.memory.allocate()?);
        }
        let swallows = interface.may_fail(Moment::BeforeSubmission)?;
        let submission = if swallows {
            Submission(half.lent.door.last().0 + 1)
        } else {
            half.lent.door.submit(&[COMMANDS])?
        };
        interface.may_fail(Moment::AfterSubmission)?;
        on_gpu.set = Some(frame.image.set);
        interface.changed = false;
        interface.asks = false;
        interface.draws_at.take_if(|_| due);
        Ok(Answer::Drawn {
            submission,
            layout: interface.layout,
        })
    }

    fn close(&mut self, target: Target) -> usize {
        if let Some(half) = &mut self.gpu {
            half.targets.remove(&target.id);
        }
        let Some(mut interface) = self.interfaces.remove(&target.id) else {
            return 0;
        };
        // uwui catches the panic of a part that it drops, and counts it.
        let panics =
            |fail: &(Failure, Moment)| matches!(fail, (Failure::Panic, Moment::AsItCloses));
        let panicked = interface.fails.extract_if(.., |fail| panics(fail)).count();
        let _ = interface.may_fail(Moment::AsItCloses);
        panicked
    }

    fn release(&mut self, _half: GpuHalf) {
        for interface in self.interfaces.values_mut() {
            let _ = interface.may_fail(Moment::AsItReleases);
        }
        self.gpu = None;
    }
}

impl GuestInCase for StandInGuest {
    fn new(held: Held) -> Self {
        Self {
            memory: Memory {
                held,
                refused: None,
            },
            gpu: None,
            interfaces: BTreeMap::new(),
        }
    }

    fn open(&mut self, target: Target) {
        let interface = Interface {
            items: vec![1, 2, 3],
            chosen: 0,
            layout: Layout(1),
            changed: true,
            asks: false,
            moves: false,
            draws_at: None,
            fails: Vec::new(),
        };
        self.interfaces.insert(target.id, interface);
    }

    fn act(&mut self, target: Target, act: Act) {
        let interface = self.interface(target);
        match act {
            Act::Change => interface.changed = true,
            Act::Move => {
                interface.layout.0 += 1;
                interface.changed = true;
            }
            Act::AddItem => {
                interface.items.insert(0, interface.items.len() as u64 + 1);
                interface.chosen += 1;
                interface.layout.0 += 1;
                interface.changed = true;
            }
            Act::DrawAt(at) => interface.draws_at = Some(at),
            Act::AskForNothing => interface.asks = true,
            Act::KeepMoving(moves) => interface.moves = moves,
            Act::Fail(failure, moment) => {
                interface.fails.push((failure, moment));
                if matches!(moment, Moment::BeforeSubmission | Moment::AfterSubmission) {
                    interface.changed = true;
                }
                // A call of the guest's own API has no fault to answer: it panics, or takes its time.
                let _ = interface.may_fail(Moment::AtOnce);
            }
        }
    }

    fn chosen(&self, target: Target) -> Choice {
        let interface = &self.interfaces[&target.id];
        Choice {
            item: interface.items[interface.chosen],
            layout: interface.layout,
        }
    }

    fn refuse_memory(&mut self, skipped: u32, times: u32) {
        self.memory.refused = Some((skipped, times));
    }
}
