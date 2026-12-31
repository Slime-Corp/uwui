//! What fails: an interface, the GPU, memory, a call that does not return.

use std::time::Duration;

use super::bed::{Bed, PERIOD, SCREEN, setup};
use super::frames::{last_frame, undefined};
use super::{
    Act, Failure, Gate, GuestInCase, HostInCase, Moment, NotOpened, Screen, Setup, Verdict, Way,
};
use crate::device::Lacking;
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
        bed.host.run(PERIOD * 10);
        let before = bed.host.shown(other).expect("it shows");
        bed.host.ask(failing);
        bed.host.ask(other);
        bed.fail(failing, Failure::Panic, moment);
        bed.host.run(PERIOD * 10);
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
        assert_eq!(bed.host.counts().panics, 1);
        assert_eq!(bed.host.counts().told, 1, "it closed without a word");
        assert_eq!(
            bed.record.doors().len(),
            2,
            "the GPU half was not made again"
        );
        bed.act(other, Act::Change);
        bed.host.run(PERIOD * 10);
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
    bed.host.run(PERIOD * 10);
    assert!(bed.record.events().contains(&Event::Closed(target.id, 1)));
    assert_eq!(bed.host.counts().panics, 1);
    assert_eq!(bed.host.counts().told, 0, "it closed as it was asked to");
    // Its panic comes after another, caught first: the interface goes no less, and the other stays.
    let other = bed.open();
    let target = bed.open();
    bed.fail(target, Failure::Panic, Moment::AsItCloses);
    bed.fail(target, Failure::Panic, Moment::BeforeSubmission);
    bed.host.run(PERIOD * 10);
    assert!(bed.record.events().contains(&Event::Closed(target.id, 1)));
    assert_eq!(bed.host.counts().panics, 3);
    assert_eq!(bed.host.counts().told, 1);
    assert!(!bed.host.is_open(target) && bed.host.is_open(other));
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
    bed.host.refuse_submissions(Refusal::Driver(-3), 1);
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
    bed.end();
}

/// A GPU that refuses every submission, or loses its device at each: the device is lent again once, then
/// the interface closes and nothing more is tried. The host's own images go on, and an interface may open
/// once the GPU takes them.
pub fn a_gpu_that_always_refuses_closes_the_interface<H, G>(way: Way)
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    for refusal in [
        Refusal::Driver(-3),
        Refusal::OutOfMemory,
        Refusal::DeviceLost,
    ] {
        let mut bed = Bed::<H, G>::new(way);
        bed.host.draw_itself(true);
        // Not without end: a host that never closes it fails below, where it would hang.
        bed.host.refuse_submissions(refusal, 2000);
        let target = bed.open_on(SCREEN);
        bed.host.run(PERIOD * 50);
        assert!(!bed.host.is_open(target), "{refusal:?}: it stays open");
        assert!(bed.host.counts().own_frames >= 49, "the host stopped");
        let refused = Event::Submitted(Err(refusal));
        let refused = bed
            .record
            .events()
            .into_iter()
            .filter(|event| *event == refused);
        assert_eq!(
            refused.count(),
            2,
            "{refusal:?}: the times that it was tried"
        );
        assert_eq!(bed.host.counts().told, 1, "it closed without a word");
        bed.host.refuse_submissions(refusal, 0);
        bed.open();
        bed.end();
    }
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
    assert_eq!(
        bed.host.counts().told,
        1,
        "the question was refused without a word"
    );
    assert_eq!(bed.record.doors().len(), 2);
    assert_eq!(bed.host.counts().leaked, 0);
}

/// The device lost while nothing runs. It is no failure of the interface's: a refusal that comes next, no
/// frame between, is the first.
pub fn a_device_lost_at_rest_is_replaced<H: HostInCase<Watched<G>>, G: GuestInCase>(way: Way) {
    let mut bed = Bed::<H, G>::new(way);
    let target = bed.open();
    let layout = bed.host.shown(target).expect("it shows").layout;
    bed.host.ask(target);
    bed.host.lose_device();
    is_back(&mut bed, target, layout);
    let refused = Failure::Fault(Fault::Driver("no pipeline".to_owned()));
    bed.fail(target, refused, Moment::BeforeSubmission);
    bed.host.lose_device();
    bed.host.run(PERIOD * 10);
    assert!(bed.host.is_open(target), "a loss at rest was counted");
    bed.end();
}

/// The device lost as the guest submits.
pub fn a_device_lost_in_a_draw_is_replaced<H: HostInCase<Watched<G>>, G: GuestInCase>(way: Way) {
    let mut bed = Bed::<H, G>::new(way);
    let target = bed.open();
    let layout = bed.host.shown(target).expect("it shows").layout;
    bed.host.ask(target);
    bed.host.refuse_submissions(Refusal::DeviceLost, 1);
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
        let mut bed = Bed::<H, G>::with(setup::<G>(way), move |guest| {
            guest.refuse_memory(skipped, 1)
        });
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
                Event::Lent(_, Err(Fault::OutOfMemory))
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

/// Two refusals in a row, no frame shown between, close the interface, whatever was refused: memory, an
/// object, or a frame said drawn that the door never took. The others stay, and the host goes on. A device
/// lost in its own draw counts as a refusal.
pub fn a_second_refusal_in_a_row_closes_the_interface<H, G>(way: Way)
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    let memory = || Failure::Fault(Fault::OutOfMemory);
    let object = || Failure::Fault(Fault::Driver("no pipeline".to_owned()));
    let lost = || Failure::Fault(Fault::DeviceLost);
    // The door that the guest has now is open: it kept one of before.
    let old_door = || Failure::Fault(Fault::Refused(Refusal::Closed));
    for refusals in [
        [memory(), memory()],
        [object(), object()],
        [Failure::Swallow, Failure::Swallow],
        [old_door(), old_door()],
        [memory(), object()],
        [lost(), lost()],
        [lost(), object()],
    ] {
        let mut bed = Bed::<H, G>::new(way);
        let other = bed.open();
        let target = bed.open();
        // Once, then a frame, then once: not in a row.
        for refusal in refusals.clone() {
            bed.fail(target, refusal, Moment::BeforeSubmission);
            bed.host.run(PERIOD * 10);
            assert!(
                bed.host.is_open(target),
                "{refusals:?}: closed at the first"
            );
        }
        assert_eq!(bed.host.counts().told, 0, "nothing closed");
        for refusal in refusals.clone() {
            bed.fail(target, refusal, Moment::BeforeSubmission);
        }
        bed.host.run(PERIOD * 20);
        assert!(!bed.host.is_open(target), "{refusals:?}: it stays open");
        assert_eq!(bed.host.counts().told, 1, "it closed without a word");
        assert!(
            bed.host.shown(other).is_some(),
            "{refusals:?}: the other went"
        );
        bed.open();
        bed.end();
    }
}

/// A failure refuses the question that is open, and the person is told, though the interface stays: the
/// refusal would else seem the program's doing. The question asked beside stays, unless the device is
/// lost, which refuses them all.
pub fn a_question_refused_by_a_failure_is_told<H, G>(way: Way)
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    let object = Fault::Driver("no pipeline".to_owned());
    let draw = Moment::BeforeSubmission;
    for (failure, moment, beside) in [
        (Failure::Fault(Fault::OutOfMemory), draw, Verdict::Open),
        (Failure::Fault(object.clone()), draw, Verdict::Open),
        (Failure::Swallow, draw, Verdict::Open),
        (Failure::Fault(Fault::DeviceLost), draw, Verdict::Refused),
        (Failure::Fault(object), Moment::AsItPrepares, Verdict::Open),
    ] {
        let mut bed = Bed::<H, G>::new(way);
        let targets = [bed.open(), bed.open()];
        let third = bed.open();
        for target in targets {
            bed.host.ask(target);
        }
        bed.fail(targets[0], failure.clone(), moment);
        if moment == Moment::AsItPrepares {
            // It has no question: nothing is told of its fault, which has the device lent again.
            bed.fail(third, failure.clone(), Moment::BeforeSubmission);
            bed.host.run(PERIOD * 10);
            // A host may prepare what is at rest only once it wants a frame.
            bed.act(targets[0], Act::Change);
        }
        bed.host.run(PERIOD * 10);
        let verdicts = targets.map(|target| bed.host.verdict(target));
        assert_eq!(
            verdicts,
            [Some(Verdict::Refused), Some(beside)],
            "{failure:?}"
        );
        for target in targets {
            assert!(bed.host.is_open(target), "{failure:?}: it closed");
        }
        assert!(
            bed.host.counts().told > 0,
            "{failure:?}: refused without a word"
        );
        bed.end();
    }
}

/// A device that lacks what the guest requires would lack it again, for every interface: all close at
/// the first fault, and the person is told.
pub fn a_device_found_lacking_closes_every_interface_at_once<H, G>(way: Way)
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    let mut bed = Bed::<H, G>::new(way);
    let targets = [bed.open(), bed.open()];
    let lacking = Lacking {
        version: None,
        names: G::needs().required,
    };
    let lacking = Failure::Fault(Fault::Lacking(lacking));
    for target in targets {
        bed.host.ask(target);
    }
    bed.fail(targets[0], lacking, Moment::BeforeSubmission);
    bed.host.run(PERIOD * 10);
    for target in targets {
        assert!(!bed.host.is_open(target), "it stays open");
        assert_eq!(bed.host.verdict(target), Some(Verdict::Refused));
    }
    let told = bed.host.counts().told;
    assert!((1..=2).contains(&told), "told {told} times");
    bed.end();
}

/// A lending refused counts for every interface open: twice in a row, all close. Refused once, each is
/// drawn whole again, so that another refusal, long after, is a first one.
pub fn a_lending_refused_twice_in_a_row_closes_every_interface<H, G>(way: Way)
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    let mut bed = Bed::<H, G>::new(way);
    let targets = [bed.open(), bed.open()];
    for _ in 0..2 {
        // Refused as it is prepared again, it is drawn whole again too.
        let failing = bed.open();
        let refused = Failure::Fault(Fault::Driver("no atlas".to_owned()));
        bed.fail(targets[0], refused, Moment::AsItPrepares);
        bed.fail(failing, Failure::Panic, Moment::AtOnce);
        bed.host.run(PERIOD * 20);
        assert!(bed.host.is_open(targets[0]), "not in a row");
    }
    // A host may prepare what is at rest later: the refusals left would come among those below.
    bed.end();
    let mut bed = Bed::<H, G>::new(way);
    let targets = [bed.open(), bed.open()];
    for _ in 0..2 {
        // Another's panic has the device lent again: neither of them had a fault of its own.
        let failing = bed.open();
        bed.host.tell(failing, move |guest| {
            guest.api(failing, |guest| guest.refuse_memory(0, 1));
        });
        for target in targets {
            bed.host.ask(target);
        }
        bed.fail(failing, Failure::Panic, Moment::AtOnce);
        bed.host.run(PERIOD * 20);
        for target in targets {
            assert!(bed.host.is_open(target), "refused once");
            assert_eq!(bed.host.verdict(target), Some(Verdict::Refused));
        }
    }
    let events = bed.record.events();
    let refused = events
        .iter()
        .filter(|event| matches!(event, Event::Lent(_, Err(Fault::OutOfMemory))));
    assert_eq!(refused.count(), 2, "no lending was refused, once each time");
    // A message about those that panicked may show still, and name these too.
    bed.end();
    let mut bed = Bed::<H, G>::new(way);
    let targets = [bed.open(), bed.open()];
    bed.host.tell(targets[0], move |guest| {
        guest.api(targets[0], |guest| guest.refuse_memory(0, 2));
    });
    bed.host.lose_device();
    bed.host.run(PERIOD * 20);
    for target in targets {
        assert!(!bed.host.is_open(target), "refused twice");
    }
    assert!(bed.host.counts().told > 0, "they closed without a word");
    let events = bed.record.events();
    let refused = events
        .iter()
        .filter(|event| matches!(event, Event::Lent(_, Err(Fault::OutOfMemory))));
    assert_eq!(refused.count(), 2, "no lending was refused");
    bed.open();
    bed.end();
}

/// A drawing that the GPU never finishes, until the driver resets it and the device is lost: twice in a
/// row, its interface closes, and that one alone, though others wait behind it on the queue, and though
/// the loss is told to a call for another. Once a frame of it shows between, it stays.
pub fn a_drawing_that_hangs_the_gpu_twice_closes_its_interface<H, G>(way: Way)
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    for told_to_another in [false, true] {
        let mut bed = Bed::<H, G>::new(way);
        let before = bed.open();
        let target = bed.open();
        let after = bed.open();
        for (devices, stays) in [(1, true), (1, true), (2, false)] {
            bed.host.hang_gpu(target, devices);
            for lost in 1..=devices {
                bed.act(before, Act::Change);
                bed.act(target, Act::Change);
                bed.host.run(PERIOD * 10);
                if told_to_another {
                    bed.host.refuse_submissions(Refusal::DeviceLost, 1);
                    // No frame of it waits behind the hang, so that every host calls for it.
                    bed.open_on(SCREEN);
                    bed.host.run(PERIOD * 5);
                } else {
                    bed.act(after, Act::Change);
                    bed.host.run(PERIOD * 5);
                    assert!(bed.host.is_open(target), "closed before the loss {lost}");
                    bed.host.lose_device();
                }
            }
            bed.host.run(PERIOD * 20);
            assert_eq!(bed.host.is_open(target), stays, "lost {devices} times");
            let told = usize::from(!stays);
            assert_eq!(bed.host.counts().told, told, "what the person is told");
            for other in [before, after] {
                assert!(bed.host.shown(other).is_some(), "another closed with it");
            }
        }
        bed.end();
    }
}

/// An interface whose own submissions lose the device, while the GPU always works for another, whose
/// frames show between: it closes all the same, or the device would be lent without end.
pub fn a_loss_told_while_the_gpu_works_for_another_counts_too<H, G>(way: Way)
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    let mut bed = Bed::<H, G>::new(way);
    let moving = bed.open();
    let slow = Screen {
        period: PERIOD * 5,
        ..SCREEN
    };
    let failing = bed.open_on(slow);
    bed.host.run(PERIOD * 20);
    bed.host.gpu_takes(PERIOD / 10);
    bed.act(moving, Act::KeepMoving(true));
    bed.host.run(PERIOD * 5);
    for _ in 0..10 {
        let lost = Failure::Fault(Fault::DeviceLost);
        bed.fail(failing, lost, Moment::BeforeSubmission);
    }
    bed.host.run(PERIOD * 200);
    assert!(
        !bed.host.is_open(failing),
        "it loses the device without end"
    );
    assert!(bed.host.counts().told > 0, "it closed without a word");
    bed.end();
}

/// Runs `bed` until `done`, on the machine's clock, for half a minute at most.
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

/// A host on the machine's clock, whose guest is in a call that does not return before `gate` opens, at
/// `moment`. The host goes on meanwhile. Its limit is far: a slow machine passes none by chance.
fn stuck<H, G>(gate: &Gate, moment: Moment) -> (Bed<H, G>, Target)
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    gate.open_after(Duration::from_secs(60));
    let setup = Setup {
        real_clock: true,
        limit: FAR,
        ..setup::<G>(Way::OnATask)
    };
    let mut bed = Bed::<H, G>::with(setup, |_| {});
    let target = bed.open_on(SCREEN);
    run_until(&mut bed, "the first image", |bed| {
        bed.host.shown(target).is_some()
    });
    bed.host.draw_itself(true);
    let told = |bed: &Bed<H, G>| {
        let events = bed.record.events();
        let told = |event: &&Event| matches!(event, Event::Told(_));
        events.iter().filter(told).count()
    };
    let before = told(&bed);
    bed.fail(target, Failure::Stall(gate.clone()), moment);
    // The guest may be in a call still: what follows would come before what it is told.
    run_until(&mut bed, "the call that tells it", |bed| told(bed) > before);
    match moment {
        Moment::AsItCloses => {
            bed.host.ask(target);
            bed.host.close(target);
        }
        Moment::AsItReleases | Moment::AsItPrepares => bed.host.lose_device(),
        _ => {}
    }
    let shown = bed.host.shown(target);
    run_until(&mut bed, "the call that does not return", |_| {
        gate.is_reached()
    });
    let own = bed.host.counts().own_frames;
    run_until(&mut bed, "an image of the host's own", |bed| {
        bed.host.counts().own_frames > own + 5
    });
    assert_eq!(
        bed.host.shown(target),
        shown,
        "{moment:?}: what shows changed"
    );
    (bed, target)
}

/// A limit that no call passes.
const FAR: Duration = Duration::from_secs(600);

/// The call in progress passes its limit: the guest is given up, and the host goes on.
fn give_up<H, G>(bed: &mut Bed<H, G>, target: Target)
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    if bed.host.is_open(target) {
        // Asked now: a device lost before would have refused it, and told of it.
        bed.host.ask(target);
    }
    let told = bed.host.counts().told;
    bed.host.set_limit(Duration::from_millis(50));
    run_until(bed, "the limit", |bed| bed.host.counts().told > told);
    bed.host.set_limit(FAR);
    assert!(!bed.host.is_open(target));
    assert_eq!(bed.host.shown(target), None);
    assert_eq!(bed.host.verdict(target), Some(Verdict::Refused));
    let own = bed.host.counts().own_frames;
    run_until(bed, "an image of the host's own", |bed| {
        bed.host.counts().own_frames > own + 5
    });
    let open = bed.host.open(SCREEN, |_, _| {
        unreachable!("nothing opens in a guest given up")
    });
    assert_eq!(open, Err(NotOpened::GivenUp));
}

/// The person closes an interface while it draws, and the draw then answers a fault, or panics: the
/// GPU half is made again as after any other, and the interface beside goes on.
pub fn a_fault_of_an_interface_closed_meanwhile_is_answered<H, G>()
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    let fault = Failure::Fault(Fault::Driver("no pipeline".to_owned()));
    for failure in [fault, Failure::Panic] {
        let gate = Gate::default();
        gate.open_after(Duration::from_secs(60));
        let setup = Setup {
            real_clock: true,
            limit: FAR,
            ..setup::<G>(Way::OnATask)
        };
        let mut bed = Bed::<H, G>::with(setup, |_| {});
        let targets = [bed.open_on(SCREEN), bed.open_on(SCREEN)];
        run_until(&mut bed, "the first images", |bed| {
            targets
                .iter()
                .all(|target| bed.host.shown(*target).is_some())
        });
        let [closed, other] = targets;
        let stall = Failure::Stall(gate.clone());
        // Told in one call: no draw comes between the two.
        bed.host.tell(closed, move |guest| {
            guest.api(closed, |guest| {
                guest.act(closed, Act::Fail(stall, Moment::BeforeSubmission));
                guest.act(closed, Act::Fail(failure, Moment::AfterSubmission));
            });
        });
        run_until(&mut bed, "the draw that waits", |_| gate.is_reached());
        bed.host.close(closed);
        gate.open();
        run_until(&mut bed, "the GPU half made again", |bed| {
            bed.record.doors().len() == 2
        });
        let before = bed.host.shown(other).expect("it stays");
        bed.act(other, Act::Change);
        run_until(&mut bed, "an image of the other", |bed| {
            let shown = bed.host.shown(other).expect("it stays");
            shown.since > before.since
        });
        assert_eq!(bed.host.counts().told, 0, "it closed as it was asked to");
        bed.end();
    }
}

/// A call that passes its limit, a draw, a close or a release: the door and the interfaces close, the
/// person is told, the host goes on. Once it returns, it submits nothing, and interfaces open again.
pub fn a_call_past_its_limit_that_returns_lets_interfaces_open_again<H, G>()
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    for moment in [
        Moment::BeforeSubmission,
        Moment::AsItCloses,
        Moment::AsItReleases,
    ] {
        let gate = Gate::default();
        let (mut bed, target) = stuck::<H, G>(&gate, moment);
        give_up(&mut bed, target);
        let submissions = bed.host.counts().submissions;
        gate.open();
        let mut opened = None;
        for _ in 0..3000 {
            opened = bed
                .host
                .open(SCREEN, |guest, target| {
                    guest.api(target, |guest| guest.open(target))
                })
                .ok();
            if opened.is_some() {
                break;
            }
            bed.host.run(PERIOD);
        }
        let target = opened.expect("the guest came back, and nothing opens");
        let refused = Event::Submitted(Err(Refusal::Closed));
        let refused = bed.record.events().contains(&refused);
        assert_eq!(refused, moment == Moment::BeforeSubmission, "{moment:?}");
        run_until(&mut bed, "an image", |bed| bed.host.shown(target).is_some());
        let taken = bed.record.doors()[0].last().0;
        assert_eq!(taken, submissions, "{moment:?}: a guest given up submitted");
        bed.end();
    }
}

/// A call that never returns, the device lost before its limit or after: the device is left behind with
/// its images, another takes its place, and the host goes on without interfaces.
pub fn a_call_that_never_returns_leaves_the_host_running<H, G>()
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    for lost_first in [true, false] {
        let gate = Gate::default();
        let (mut bed, target) = stuck::<H, G>(&gate, Moment::BeforeSubmission);
        if lost_first {
            bed.host.lose_device();
        }
        give_up(&mut bed, target);
        if !lost_first {
            bed.host.lose_device();
        }
        let counts = bed.host.counts();
        assert_eq!(
            counts.images, 0,
            "images of the lost device are still counted on"
        );
        assert!(
            counts.leaked >= 2,
            "the guest's images were destroyed under it"
        );
        let own = counts.own_frames;
        run_until(&mut bed, "an image of the host's own", |bed| {
            bed.host.counts().own_frames > own + 5
        });
        bed.end_without_the_guest();
        // Lets the guest's thread end.
        gate.open();
    }
}

/// The device lost while the guest prepares an interface on it: the door that the host closed refuses the
/// guest, and that counts for no refusal of the GPU's. One that comes next is a first one, and the
/// interface stays.
pub fn a_device_lost_as_an_interface_prepares_is_no_refusal<H, G>()
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    let gate = Gate::default();
    let (mut bed, target) = stuck::<H, G>(&gate, Moment::AsItPrepares);
    bed.host.lose_device();
    bed.fail(
        target,
        Failure::Fault(Fault::Driver("no pipeline".to_owned())),
        Moment::BeforeSubmission,
    );
    let drawn = bed.drawn(target);
    gate.open();
    run_until(&mut bed, "a frame", |bed| {
        bed.drawn(target) > drawn || !bed.host.is_open(target)
    });
    assert!(bed.host.is_open(target), "it closed at the first refusal");
    let events = bed.record.events();
    let refused = |event: &Event| {
        matches!(
            event,
            Event::Prepared(_, Err(Fault::DeviceLost | Fault::Refused(Refusal::Closed)))
        )
    };
    assert!(events.iter().any(refused), "nothing refused the guest");
    bed.end();
}

/// The device lost while the guest prepares an interface on it, then a question asked, before that call
/// answers: what it answers is of the same loss, which refuses nothing twice.
pub fn a_question_asked_after_a_loss_stays_open<H, G>()
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    let gate = Gate::default();
    let (mut bed, target) = stuck::<H, G>(&gate, Moment::AsItPrepares);
    bed.host.lose_device();
    bed.host.ask(target);
    let drawn = bed.drawn(target);
    gate.open();
    run_until(&mut bed, "a frame", |bed| bed.drawn(target) > drawn);
    assert_eq!(bed.host.verdict(target), Some(Verdict::Open));
    assert_eq!(bed.host.counts().told, 0, "nothing was refused");
    bed.end();
}

/// The device lost with no question open, one asked while the guest releases it, and then the lending
/// refused: that is what refuses the question, and the person is told.
pub fn a_question_refused_by_a_lending_is_told<H, G>()
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    let gate = Gate::default();
    gate.open_after(Duration::from_secs(60));
    let setup = Setup {
        real_clock: true,
        limit: FAR,
        ..setup::<G>(Way::OnATask)
    };
    let mut bed = Bed::<H, G>::with(setup, |_| {});
    let target = bed.open_on(SCREEN);
    run_until(&mut bed, "the first image", |bed| {
        bed.host.shown(target).is_some()
    });
    let stall = Failure::Stall(gate.clone());
    bed.host.tell(target, move |guest| {
        guest.api(target, |guest| {
            guest.act(target, Act::Fail(stall, Moment::AsItReleases));
            guest.refuse_memory(0, 1);
        });
    });
    run_until(&mut bed, "the call that tells it", |bed| {
        let events = bed.record.events();
        events.iter().any(|event| matches!(event, Event::Told(_)))
    });
    bed.host.lose_device();
    run_until(&mut bed, "the release", |_| gate.is_reached());
    assert_eq!(bed.host.counts().told, 0, "no question was open");
    bed.host.ask(target);
    let drawn = bed.drawn(target);
    gate.open();
    run_until(&mut bed, "a frame", |bed| bed.drawn(target) > drawn);
    let events = bed.record.events();
    let refused = |event: &Event| matches!(event, Event::Lent(_, Err(Fault::OutOfMemory)));
    assert!(events.iter().any(refused), "no lending was refused");
    assert_eq!(bed.host.verdict(target), Some(Verdict::Refused));
    run_until(&mut bed, "a word to the person", |bed| {
        bed.host.counts().told > 0
    });
    bed.end();
}
