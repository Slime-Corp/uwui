//! A question to the person, and the presses that grant it.

use std::time::Duration;

use uwui_types::time::Instant;

use super::bed::{Bed, PERIOD};
use super::{Act, GuestInCase, HostInCase, Verdict, Way};
use crate::guest::Target;
use crate::standing::GRANT_DELAY;
use crate::watch::Watched;

/// Ends a press on the chosen item of `target`, which began `ago`.
fn press<H, G>(bed: &mut Bed<H, G>, target: Target, ago: Duration)
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    let now = bed.host.now();
    let began = Instant::ZERO + (now - Instant::ZERO).saturating_sub(ago);
    bed.host.press(target, began, move |guest| {
        guest.api(target, |guest| guest.chosen(target))
    });
}

/// An interface that closes while the GPU draws it leaves the screen at once. What it held goes once the
/// GPU is done with it, and not what another holds.
pub fn an_interface_closes_with_an_image_in_flight<H, G>(way: Way)
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    let mut bed = Bed::<H, G>::new(way);
    let other = bed.open();
    let alone = (bed.host.counts().images, bed.held.count());
    let target = bed.open();
    bed.host.ask(target);
    bed.host.hold_gpu(true);
    bed.act(target, Act::Change);
    bed.host.run(PERIOD * 3);
    bed.host.close(target);
    assert!(!bed.host.is_open(target));
    assert_eq!(bed.host.shown(target), None, "it stays on the screen");
    assert_eq!(bed.host.verdict(target), Some(Verdict::Refused));
    bed.host.run(PERIOD * 10);
    bed.host.hold_gpu(false);
    bed.host.run(PERIOD * 10);
    let left = (bed.host.counts().images, bed.held.count());
    assert_eq!(left, alone, "what it held is left");
    assert_eq!(bed.host.counts().told, 0, "it closed as it was asked to");
    assert!(bed.host.shown(other).is_some());
    bed.end();
}

/// A press that began before the layout had stood half a second grants nothing: as the interface opens,
/// after a box moved, while the frame that moves it is not drawn or not shown yet, and after the device
/// was lost. A change that moves no box starts nothing again.
pub fn a_press_begun_too_early_grants_nothing<H, G>(way: Way)
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    let mut bed = Bed::<H, G>::new(way);
    let target = bed.open();
    bed.host.ask(target);
    let early = |bed: &mut Bed<H, G>, what: &str| {
        // Held long enough, it still began too early.
        let shown = bed.host.shown(target).expect("it shows").since;
        bed.host.run(GRANT_DELAY * 2);
        let since = bed.host.now() - shown;
        press(bed, target, since.saturating_sub(GRANT_DELAY - PERIOD));
        assert_eq!(bed.host.verdict(target), Some(Verdict::Open), "{what}");
    };
    early(&mut bed, "at the opening");
    bed.act(target, Act::Move);
    bed.host.run(PERIOD * 5);
    press(&mut bed, target, Duration::ZERO);
    assert_eq!(
        bed.host.verdict(target),
        Some(Verdict::Open),
        "just after a move"
    );
    early(&mut bed, "after a move");
    // The box moves as the press ends, before any frame is drawn, then while the GPU draws it.
    bed.act(target, Act::Move);
    press(&mut bed, target, Duration::ZERO);
    assert_eq!(
        bed.host.verdict(target),
        Some(Verdict::Open),
        "before a move is drawn"
    );
    bed.host.run(GRANT_DELAY * 2);
    bed.host.hold_gpu(true);
    bed.act(target, Act::Move);
    bed.host.run(PERIOD * 3);
    press(&mut bed, target, Duration::ZERO);
    assert_eq!(
        bed.host.verdict(target),
        Some(Verdict::Open),
        "before a move shows"
    );
    // No image is free: what moves now waits to be drawn.
    bed.act(target, Act::AddItem);
    bed.host.run(GRANT_DELAY * 2);
    press(&mut bed, target, Duration::ZERO);
    assert_eq!(
        bed.host.verdict(target),
        Some(Verdict::Open),
        "with no image free"
    );
    bed.host.hold_gpu(false);
    bed.host.run(GRANT_DELAY + PERIOD * 5);
    bed.act(target, Act::Change);
    bed.host.run(PERIOD * 5);
    press(&mut bed, target, Duration::ZERO);
    assert!(matches!(
        bed.host.verdict(target),
        Some(Verdict::Granted(_))
    ));
    // It left the screen with the device, and stands there anew.
    bed.host.lose_device();
    bed.host.run(PERIOD * 10);
    bed.host.ask(target);
    early(&mut bed, "after the device was lost");
    bed.end();
}

/// The item chosen by the keyboard stays the one that Enter grants, though another came above it.
pub fn a_press_grants_the_item_that_was_chosen_though_the_list_moves<H, G>(way: Way)
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    let mut granted = [false, true].map(|moves| {
        let mut bed = Bed::<H, G>::new(way);
        let target = bed.open();
        bed.host.ask(target);
        if moves {
            bed.act(target, Act::AddItem);
        }
        bed.host.run(GRANT_DELAY * 2);
        press(&mut bed, target, Duration::ZERO);
        let verdict = bed.host.verdict(target);
        assert!(matches!(verdict, Some(Verdict::Granted(_))), "{verdict:?}");
        bed.end();
        verdict
    });
    let [still, moved] = &mut granted;
    assert_eq!(still, moved, "the choice followed its rank");
}

/// Refusing works at once, and so does what refuses for the person: the end of the program that asked,
/// and the session that locks. No press grants anything after.
pub fn nothing_but_a_press_grants<H, G>(way: Way)
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    type Refuse<H> = fn(&mut H, Target);
    let refusals: [(&str, Refuse<H>); 3] = [
        ("the person refuses", |host, target| host.refuse(target)),
        ("the program that asked ends", |host, target| {
            host.asker_ends(target)
        }),
        ("the session locks", |host, _| host.lock()),
    ];
    for (what, refuse) in refusals {
        let mut bed = Bed::<H, G>::new(way);
        let target = bed.open();
        bed.host.ask(target);
        refuse(&mut bed.host, target);
        assert_eq!(bed.host.verdict(target), Some(Verdict::Refused), "{what}");
        bed.host.run(GRANT_DELAY * 2);
        press(&mut bed, target, Duration::ZERO);
        assert_eq!(
            bed.host.verdict(target),
            Some(Verdict::Refused),
            "{what}, then a press"
        );
        assert_eq!(bed.host.counts().told, 0, "{what}: nothing failed");
        bed.host.lose_device();
        bed.host.run(PERIOD * 10);
        assert_eq!(bed.host.counts().told, 0, "{what}: no question was open");
        assert!(bed.host.is_open(target));
        bed.end();
    }
}
