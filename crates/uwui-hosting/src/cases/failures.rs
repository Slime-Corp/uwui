//! What fails: an interface, the GPU, memory, a call that does not return.

use std::time::Duration;

use super::bed::{Bed, PERIOD, SCREEN, setup};
use super::frames::{last_frame, undefined};
use super::{Act, Failure, Gate, GuestInCase, HostInCase, Moment, NotOpened, Setup, Verdict, Way};
use crate::door::Refusal;
use crate::guest::{Fault, Layout, Target};
use crate::image::Contents;
use crate::watch::{Event, Watched};

/// A panic in an event, or in a draw before or after its submission, closes that interface and refuses
/// its question. The other keeps its state, and is drawn again on a GPU half made anew.
pub fn a_panic_closes_its_interface_alone<H: HostInCase<Watched<G>>, G: GuestInCase>(way: Way) {
    for moment in [
        Moment::AtOnce,
        Moment::BeforeSubmission,
        Moment::AfterSubmission,
    ] {
        let mut bed = Bed::<H, G>::new(way);
        let other = bed.open();
        let failing = bed.open();
        bed.act(other, Act::Move);
        bed.host.run(PERIOD * 5);
        let before = bed.host.shown(other).expect("it shows");
        bed.host.ask(failing);
        bed.host.ask(other);
        bed.fail(failing, Failure::Panic, moment);
        bed.host.run(PERIOD * 5);
        assert!(
            !bed.host.is_open(failing),
            "{moment:?}: the interface that panicked is open"
        );
        assert_eq!(bed.host.shown(failing), None);
        assert_eq!(bed.host.verdict(failing), Some(Verdict::Refused));
        assert_eq!(bed.host.verdict(other), Some(Verdict::Open));
        assert_eq!(
            bed.host.shown(other),
            Some(before),
            "{moment:?}: the other did not stay"
        );
        assert_eq!((bed.host.counts().panics, bed.host.counts().told), (1, 1));
        assert_eq!(
            bed.record.doors().len(),
            2,
            "the GPU half was not made again"
        );
        bed.act(other, Act::Change);
        bed.host.run(PERIOD * 5);
        let after = bed.host.shown(other).expect("it shows");
        assert!(
            after.since > before.since,
            "{moment:?}: the other is not drawn any more"
        );
        assert_eq!(
            after.layout, before.layout,
            "{moment:?}: the other lost its state"
        );
        // It may be built again.
        bed.open();
        bed.end();
    }
}

/// A part of an interface that panics as it is dropped is counted, and all the rest goes.
pub fn a_panic_while_dropping_is_counted<H: HostInCase<Watched<G>>, G: GuestInCase>(way: Way) {
    let mut bed = Bed::<H, G>::new(way);
    let target = bed.open();
    bed.fail(target, Failure::Panic, Moment::AsItCloses);
    bed.host.close(target);
    bed.host.run(PERIOD * 5);
    assert!(bed.record.events().contains(&Event::Closed(target.id, 1)));
    assert_eq!(bed.host.counts().panics, 1);
    // One that panicked first is dropped no less.
    let target = bed.open();
    bed.fail(target, Failure::Panic, Moment::AsItCloses);
    bed.host.lose_device();
    bed.host.close(target);
    bed.host.run(PERIOD * 5);
    assert!(bed.record.events().contains(&Event::Closed(target.id, 1)));
    bed.end();
}

/// A fault on the very first image, before or after a submission: nothing of it shows, and the next is
/// drawn whole, into an image that is said to hold nothing.
pub fn a_fault_on_the_first_image_leaves_the_next_whole<H, G>(way: Way)
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    for moment in [Moment::BeforeSubmission, Moment::AfterSubmission] {
        let mut bed = Bed::<H, G>::new(way);
        let target = bed.open_on(SCREEN);
        let fault = Fault::Driver("a test's".to_owned());
        bed.fail(target, Failure::Fault(fault.clone()), moment);
        bed.host.run(PERIOD * 10);
        let draws = bed.record.draws(target);
        assert_eq!(draws[0].1, Err(fault));
        assert_eq!(
            undefined(&draws),
            draws.len(),
            "{moment:?}: what a fault left is said kept"
        );
        let shown = bed.host.shown(target).expect("the next image shows");
        assert_eq!(last_frame(&bed, target).image.image, shown.image);
        assert_eq!(bed.host.counts().panics, 0);
        bed.end();
    }
}

/// A frame that the guest says drawn, whose submission the door never took, is a fault: its image never
/// shows, and the frame is drawn again.
pub fn a_frame_said_drawn_that_was_not_submitted_is_a_fault<H, G>(way: Way)
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    let mut bed = Bed::<H, G>::new(way);
    let target = bed.open();
    let before = bed.host.shown(target).expect("it shows");
    let doors = bed.record.doors().len();
    bed.fail(target, Failure::Swallow, Moment::BeforeSubmission);
    bed.host.run(PERIOD * 10);
    let draws = bed.record.draws(target);
    let swallowed = draws
        .iter()
        .position(|draw| draw.1 == Err(Fault::NotSubmitted));
    let swallowed = swallowed.expect("the frame was believed");
    assert!(draws.len() > swallowed + 1, "it was not drawn again");
    assert_eq!(draws[swallowed + 1].0.image.contents, Contents::Undefined);
    assert_eq!(
        bed.record.doors().len(),
        doors + 1,
        "the GPU half was not made again"
    );
    let after = bed.host.shown(target).expect("it shows");
    assert!(after.since > before.since);
    bed.end();
}

/// A submission that the driver refuses: the GPU half is made again, and the interface keeps its state.
pub fn a_submission_refused_makes_the_gpu_half_again<H, G>(way: Way)
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    let mut bed = Bed::<H, G>::new(way);
    let target = bed.open();
    bed.act(target, Act::Move);
    bed.host.run(PERIOD * 5);
    let before = bed.host.shown(target).expect("it shows");
    bed.host.ask(target);
    bed.host.refuse_next(Refusal::Driver(-3));
    bed.act(target, Act::Change);
    bed.host.run(PERIOD * 10);
    let refused = Event::Submitted(Err(Refusal::Driver(-3)));
    assert!(bed.record.events().contains(&refused));
    assert_eq!(
        bed.host.verdict(target),
        Some(Verdict::Refused),
        "a fault left the question open"
    );
    let after = bed.host.shown(target).expect("it shows");
    assert!(after.since > before.since);
    assert_eq!(after.layout, before.layout, "the interface lost its state");
    assert_eq!(bed.host.counts().told, 0);
    bed.end();
}

/// Checks that `target`, whose device was lost, is drawn whole on another, its state kept.
fn is_back<H, G>(bed: &mut Bed<H, G>, target: Target, layout: Layout)
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    bed.host.run(PERIOD * 10);
    assert!(bed.host.is_open(target));
    let shown = bed.host.shown(target).expect("the interface is not back");
    assert_eq!(shown.layout, layout, "the interface lost its state");
    assert_eq!(last_frame(bed, target).image.contents, Contents::Undefined);
    assert_eq!(
        bed.host.verdict(target),
        Some(Verdict::Refused),
        "a loss left the question open"
    );
    assert_eq!(bed.record.doors().len(), 2);
    assert_eq!(bed.host.counts().leaked, 0);
}

/// The device lost while nothing runs.
pub fn a_device_lost_at_rest_is_replaced<H: HostInCase<Watched<G>>, G: GuestInCase>(way: Way) {
    let mut bed = Bed::<H, G>::new(way);
    let target = bed.open();
    let layout = bed.host.shown(target).expect("it shows").layout;
    bed.host.ask(target);
    bed.host.lose_device();
    is_back(&mut bed, target, layout);
    bed.end();
}

/// The device lost as the guest submits.
pub fn a_device_lost_in_a_draw_is_replaced<H: HostInCase<Watched<G>>, G: GuestInCase>(way: Way) {
    let mut bed = Bed::<H, G>::new(way);
    let target = bed.open();
    let layout = bed.host.shown(target).expect("it shows").layout;
    bed.host.ask(target);
    bed.host.refuse_next(Refusal::DeviceLost);
    bed.act(target, Act::Change);
    is_back(&mut bed, target, layout);
    let lost = bed
        .record
        .draws(target)
        .into_iter()
        .filter(|draw| draw.1 == Err(Fault::DeviceLost));
    assert_eq!(lost.count(), 1);
    bed.end();
}

/// The device lost while the GPU draws: the guest's work is never reached, and nothing waits for it.
pub fn a_device_lost_with_an_image_in_flight_is_replaced<H, G>(way: Way)
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    let mut bed = Bed::<H, G>::new(way);
    let target = bed.open();
    let layout = bed.host.shown(target).expect("it shows").layout;
    bed.host.ask(target);
    bed.host.hold_gpu(true);
    bed.act(target, Act::Change);
    bed.host.run(PERIOD * 3);
    bed.host.lose_device();
    bed.host.hold_gpu(false);
    is_back(&mut bed, target, layout);
    bed.end();
}

/// Memory refused at each allocation of an interface that opens then changes, one after the other: it
/// shows in the end, each time.
pub fn memory_refused_once_anywhere_closes_nothing<H, G>(way: Way)
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    for skipped in 0.. {
        assert!(skipped < 1000, "the guest allocates without end");
        let mut bed = Bed::<H, G>::with(setup::<G>(way), move |guest| guest.refuse_memory(skipped));
        let target = bed.open_on(SCREEN);
        bed.host.run(PERIOD * 10);
        bed.act(target, Act::Change);
        bed.host.run(PERIOD * 10);
        assert!(
            bed.host.shown(target).is_some(),
            "allocation {skipped} closed the interface"
        );
        let lacked = bed.record.events().iter().any(|event| {
            matches!(
                event,
                Event::Lent(Err(Fault::OutOfMemory))
                    | Event::Prepared(_, Err(Fault::OutOfMemory))
                    | Event::Drew(_, _, Err(Fault::OutOfMemory))
            )
        });
        bed.end();
        if !lacked {
            assert!(skipped > 0, "no memory was refused");
            return;
        }
    }
}

/// Memory refused twice in a row, no frame drawn between, closes the interface and tells the person. The
/// host goes on.
pub fn memory_refused_twice_in_a_row_closes_the_interface<H, G>(way: Way)
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    let mut bed = Bed::<H, G>::new(way);
    let target = bed.open();
    // Once, then a frame, then once: not in a row.
    for _ in 0..2 {
        bed.fail(
            target,
            Failure::Fault(Fault::OutOfMemory),
            Moment::BeforeSubmission,
        );
        bed.host.run(PERIOD * 10);
        assert!(bed.host.is_open(target));
    }
    bed.host.ask(target);
    bed.host.refuse_next(Refusal::OutOfMemory);
    bed.fail(
        target,
        Failure::Fault(Fault::OutOfMemory),
        Moment::BeforeSubmission,
    );
    bed.host.run(PERIOD * 10);
    assert!(!bed.host.is_open(target), "it stays open without memory");
    assert_eq!(bed.host.verdict(target), Some(Verdict::Refused));
    assert_eq!(bed.host.counts().told, 1);
    bed.open();
    bed.end();
}

/// A host on the machine's clock, for the calls that do not return.
fn on_the_machines_clock<H, G>() -> Bed<H, G>
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    let setup = Setup {
        real_clock: true,
        limit: Duration::from_secs(2),
        ..setup::<G>(Way::OnATask)
    };
    Bed::with(setup, |_| {})
}

/// Runs `bed` until `done`, for half a minute at most.
fn run_until<H, G>(bed: &mut Bed<H, G>, what: &str, done: impl Fn(&Bed<H, G>) -> bool)
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    for _ in 0..3000 {
        if done(bed) {
            return;
        }
        bed.host.run(PERIOD);
    }
    panic!("in half a minute, {what} did not come");
}

/// A bed whose guest does not return from a draw, and was given up. The host went on meanwhile, the last
/// image shown until then.
fn given_up<H, G>(gate: &Gate) -> Bed<H, G>
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    let mut bed = on_the_machines_clock::<H, G>();
    let target = bed.open_on(SCREEN);
    run_until(&mut bed, "the first image", |bed| {
        bed.host.shown(target).is_some()
    });
    let shown = bed.host.shown(target);
    bed.host.ask(target);
    bed.host.draw_itself(true);
    bed.fail(
        target,
        Failure::Stall(gate.clone()),
        Moment::BeforeSubmission,
    );
    run_until(&mut bed, "the draw that does not return", |_| {
        gate.is_reached()
    });
    let own = bed.host.counts().own_frames;
    run_until(&mut bed, "an image of the host's own", |bed| {
        bed.host.counts().own_frames > own
    });
    if bed.host.is_open(target) {
        assert_eq!(bed.host.shown(target), shown);
    }
    run_until(&mut bed, "the limit", |bed| !bed.host.is_open(target));
    assert_eq!(bed.host.verdict(target), Some(Verdict::Refused));
    assert_eq!(bed.host.counts().told, 1);
    let own = bed.host.counts().own_frames;
    run_until(&mut bed, "an image of the host's own", |bed| {
        bed.host.counts().own_frames > own + 5
    });
    let open = bed.host.open(SCREEN, |_, _| {
        unreachable!("nothing opens in a guest given up")
    });
    assert_eq!(open, Err(NotOpened::GivenUp));
    bed
}

/// A call that passes its limit: the door and the interfaces close, the person is told, the host goes on.
/// Once it returns, it submits nothing, and interfaces open again.
pub fn a_call_past_its_limit_that_returns_lets_interfaces_open_again<H, G>()
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    let gate = Gate::default();
    let mut bed = given_up::<H, G>(&gate);
    let submissions = bed.host.counts().submissions;
    gate.open();
    let refused = Event::Submitted(Err(Refusal::Closed));
    run_until(&mut bed, "the call's return", |bed| {
        bed.record.events().contains(&refused)
    });
    assert_eq!(bed.host.counts().submissions, submissions);
    let open = |bed: &mut Bed<H, G>| {
        bed.host.open(SCREEN, |guest, target| {
            guest.api(target, |guest| guest.open(target))
        })
    };
    let mut target = open(&mut bed);
    for _ in 0..3000 {
        if target.is_ok() {
            break;
        }
        bed.host.run(PERIOD);
        target = open(&mut bed);
    }
    let target = target.expect("the guest came back, and nothing opens");
    run_until(&mut bed, "an image", |bed| bed.host.shown(target).is_some());
    bed.end();
}

/// A call that never returns, the device lost meanwhile: the device is left behind with its images,
/// another takes its place, and the host goes on without interfaces.
pub fn a_call_that_never_returns_leaves_the_host_running<H, G>()
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    let gate = Gate::default();
    let mut bed = given_up::<H, G>(&gate);
    bed.host.lose_device();
    let counts = bed.host.counts();
    assert_eq!(
        counts.images, 0,
        "images of the lost device are still counted on"
    );
    assert!(
        counts.leaked > 0,
        "the guest's images were destroyed under it"
    );
    let own = counts.own_frames;
    run_until(&mut bed, "an image of the host's own", |bed| {
        bed.host.counts().own_frames > own + 5
    });
    bed.end_without_the_guest();
    // Lets the test's thread end.
    gate.open();
}
