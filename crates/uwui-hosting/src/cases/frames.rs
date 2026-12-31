//! Images, times, and what a frame costs.

use std::time::Duration;

use uwui_types::time::Instant;

use super::bed::{BUDGET, Bed, PERIOD, SCREEN};
use super::{Act, GuestInCase, HostInCase, Screen, Way};
use crate::guest::{Answer, Effects, Frame, Target};
use crate::image::{Contents, Size};
use crate::watch::Watched;

/// An image shows once the GPU has drawn it, the one before staying until then, and the host's own images
/// go on meanwhile.
pub fn an_image_shows_once_the_gpu_has_drawn_it<H: HostInCase<Watched<G>>, G: GuestInCase>(
    way: Way,
) {
    let mut bed = Bed::<H, G>::new(way);
    let target = bed.open();
    let before = bed.host.shown(target);
    bed.host.draw_itself(true);
    bed.host.hold_gpu(true);
    bed.act(target, Act::Change);
    let drawn = bed.drawn(target);
    let own = bed.host.counts().own_frames;
    bed.host.run(PERIOD * 50);
    assert_eq!(bed.drawn(target), drawn + 1);
    assert_eq!(
        bed.host.shown(target),
        before,
        "an image shows that is not drawn"
    );
    assert!(
        bed.host.counts().own_frames >= own + 49,
        "the host waited for the guest"
    );
    bed.host.hold_gpu(false);
    bed.host.run(PERIOD * 2);
    assert_ne!(bed.host.shown(target), before);
    bed.end();
}

/// With every image shown or in flight, nothing is drawn; drawing starts again as one is free.
pub fn nothing_is_drawn_while_no_image_is_free<H: HostInCase<Watched<G>>, G: GuestInCase>(
    way: Way,
) {
    let mut bed = Bed::<H, G>::new(way);
    let target = bed.open();
    bed.act(target, Act::KeepMoving(true));
    bed.host.run(PERIOD * 5);
    bed.host.hold_gpu(true);
    bed.host.run(PERIOD * 5);
    let shown = bed.host.shown(target).expect("it shows");
    let drawn = bed.drawn(target);
    bed.host.run(PERIOD * 50);
    assert_eq!(bed.drawn(target), drawn, "a frame was drawn into no image");
    assert_eq!(bed.host.shown(target), Some(shown));
    // What was drawn for later than it went elsewhere.
    let since = bed
        .record
        .draws(target)
        .into_iter()
        .filter(|draw| draw.0.shows_at > shown.since);
    let mut since = since.map(|draw| draw.0.image.image);
    assert!(
        since.all(|image| image != shown.image),
        "a frame was drawn into the image that shows"
    );
    bed.host.hold_gpu(false);
    bed.host.run(PERIOD * 10);
    assert!(bed.drawn(target) > drawn + 5, "drawing did not start again");
    bed.end();
}

/// While nothing changes, for an hour: no call, no submission, no wake.
pub fn nothing_runs_at_rest<H: HostInCase<Watched<G>>, G: GuestInCase>(way: Way) {
    let mut bed = Bed::<H, G>::new(way);
    let target = bed.open();
    bed.open();
    bed.act(target, Act::Change);
    bed.host.run(PERIOD * 5);
    let before = (bed.host.counts(), bed.record.events().len());
    bed.host.run(Duration::from_secs(3600));
    assert_eq!((bed.host.counts(), bed.record.events().len()), before);
    bed.end();
}

/// A frame that changes nothing is said so: the image that shows stays, and what was drawn is not again.
pub fn a_frame_that_changes_nothing_leaves_the_one_before<H, G>(way: Way)
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    let mut bed = Bed::<H, G>::new(way);
    let target = bed.open();
    let (shown, submissions) = (bed.host.shown(target), bed.host.counts().submissions);
    bed.act(target, Act::AskForNothing);
    bed.host.run(PERIOD * 5);
    let draws = bed.record.draws(target);
    assert_eq!(
        draws.last().map(|(_, answer)| answer.clone()),
        Some(Ok(Answer::Unchanged))
    );
    assert_eq!(bed.host.shown(target), shown);
    assert_eq!(bed.host.counts().submissions, submissions);
    // The image that was not touched is good for the next frame.
    bed.act(target, Act::Change);
    bed.host.run(PERIOD * 5);
    assert_ne!(bed.host.shown(target), shown);
    bed.end();
}

/// The frame asked for at a time is the first that shows then or after, though the machine slept
/// meanwhile: the time asleep counts.
pub fn times_are_kept_and_the_time_asleep_counts<H, G>(way: Way)
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    let mut bed = Bed::<H, G>::new(way);
    let target = bed.open();
    let last = |bed: &Bed<H, G>| {
        bed.record
            .draws(target)
            .last()
            .expect("it was drawn")
            .0
            .shows_at
    };
    let asked = bed.host.now() + Duration::from_millis(1234);
    bed.act(target, Act::DrawAt(asked));
    bed.host.run(Duration::from_millis(1200));
    let drawn = bed.drawn(target);
    assert!(last(&bed) < asked);
    bed.host.run(Duration::from_millis(100));
    assert_eq!(bed.drawn(target), drawn + 1);
    assert!(
        last(&bed) >= asked && last(&bed) - asked < PERIOD,
        "it shows {:?}",
        last(&bed)
    );

    let shown = bed.host.shown(target).expect("it shows");
    assert_eq!(
        shown.since,
        last(&bed),
        "it shows at another time than its draw was told"
    );

    let asked = bed.host.now() + Duration::from_secs(3600);
    bed.act(target, Act::DrawAt(asked));
    bed.host.run(PERIOD);
    bed.host.sleep(Duration::from_secs(3599));
    bed.host.run(Duration::from_millis(900));
    assert_eq!(bed.drawn(target), drawn + 1, "it was drawn too early");
    bed.host.run(Duration::from_millis(200));
    assert_eq!(
        bed.drawn(target),
        drawn + 2,
        "the time asleep did not count"
    );
    assert!(last(&bed) >= asked && last(&bed) - asked < PERIOD);
    bed.end();
}

/// A new size, then a new scale, while the GPU still draws: the image before stays until one of the new
/// set shows, and what the old set held goes.
pub fn a_new_size_and_scale_wait_for_the_image_in_flight<H, G>(way: Way)
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    let mut bed = Bed::<H, G>::new(way);
    let target = bed.open();
    let mut screen = SCREEN;
    let mut images = (bed.host.counts().images, bed.held.count());
    for change in 0..2 {
        let before = bed.host.shown(target).expect("it shows");
        bed.host.hold_gpu(true);
        bed.act(target, Act::Change);
        bed.host.run(PERIOD * 2);
        if change == 0 {
            screen.size = Size {
                width: 640,
                height: 480,
            };
        } else {
            screen.scale = 1.5;
        }
        bed.host.change_screen(target, screen);
        bed.host.run(PERIOD * 10);
        assert_eq!(bed.host.shown(target), Some(before));
        bed.host.hold_gpu(false);
        bed.host.run(PERIOD * 10);
        let after = bed.host.shown(target).expect("it shows");
        assert_eq!((after.size, after.scale.to_bits()), of(screen));
        let image = last_frame(&bed, target).image;
        assert_eq!((image.size, image.scale.to_bits()), of(screen));
        // Both images of the new set are drawn once more, so that the two sets hold as much.
        for _ in 0..2 {
            bed.act(target, Act::Change);
            bed.host.run(PERIOD * 3);
        }
        let now = (bed.host.counts().images, bed.held.count());
        if change == 0 {
            images.1 = now.1;
        }
        assert_eq!(now, images, "what the old set held is left");
    }
    bed.end();
}

/// Two interfaces, on screens of different rates and scales, are each drawn at their screen's. One that
/// goes to a faster screen as it moves takes its rate.
pub fn two_screens_keep_their_own_rate_and_scale<H, G>(way: Way)
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    let mut bed = Bed::<H, G>::new(way);
    let slow = Screen {
        period: Duration::from_millis(16),
        ..SCREEN
    };
    let fast = Screen {
        period: Duration::from_millis(4),
        size: Size {
            width: 500,
            height: 300,
        },
        scale: 1.75,
    };
    let targets = [slow, fast].map(|screen| (bed.open_on(screen), screen));
    for (target, _) in targets {
        bed.act(target, Act::KeepMoving(true));
    }
    bed.host.run(Duration::from_secs(1));
    for (target, screen) in targets {
        let shown = bed.host.shown(target).expect("it shows");
        assert_eq!((shown.size, shown.scale.to_bits()), of(screen));
        let image = last_frame(&bed, target).image;
        assert_eq!((image.size, image.scale.to_bits()), of(screen));
        let gaps = gaps(
            &bed.record
                .draws(target)
                .into_iter()
                .map(|draw| draw.0)
                .collect::<Vec<_>>(),
        );
        assert!(gaps.len() > 50, "{} frames of {target:?}", gaps.len());
        let steady = gaps.iter().skip(5).all(|gap| *gap == screen.period);
        assert!(steady, "the frames of {target:?} are spaced by {gaps:?}");
    }
    let (moved, _) = targets[0];
    let faster = Screen {
        period: fast.period,
        ..slow
    };
    for screen in [faster, slow, fast] {
        bed.host.change_screen(moved, screen);
        // It changes between two images.
        bed.host.run(Duration::from_millis(101));
        let shown = bed.host.shown(moved).expect("it shows");
        assert_eq!((shown.size, shown.scale.to_bits()), of(screen));
        let frames: Vec<_> = bed
            .record
            .draws(moved)
            .into_iter()
            .map(|draw| draw.0)
            .collect();
        assert_eq!(gaps(&frames).last(), Some(&screen.period));
    }
    bed.end();
}

/// The size and the scale of `screen`, to compare.
fn of(screen: Screen) -> (Size, u64) {
    (screen.size, screen.scale.to_bits())
}

/// The times between the frames.
fn gaps(frames: &[Frame]) -> Vec<Duration> {
    frames
        .windows(2)
        .map(|pair| pair[1].shows_at - pair[0].shows_at)
        .collect()
}

/// An interface that costs the GPU too much is asked for fewer effects first, then for a whole division
/// of the screen's rate, kept a second at least. It gets both back once it costs little, not at once.
pub fn too_costly_an_interface_loses_effects_then_its_rate<H, G>(way: Way)
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    let mut bed = Bed::<H, G>::new(way);
    let target = bed.open();
    bed.act(target, Act::KeepMoving(true));
    bed.host.run(PERIOD * 5);
    // The frames drawn since `since`, with the time between each and the one before.
    let since = |bed: &Bed<H, G>, since: Instant| -> Vec<(Effects, u32)> {
        let frames: Vec<_> = bed
            .record
            .draws(target)
            .into_iter()
            .map(|draw| draw.0)
            .collect();
        let gaps = gaps(&frames);
        let frames = frames
            .iter()
            .skip(1)
            .zip(gaps)
            .filter(|(frame, _)| frame.shows_at > since);
        frames
            .map(|(frame, gap)| {
                assert_eq!(
                    gap.as_nanos() % PERIOD.as_nanos(),
                    0,
                    "no whole division of the rate"
                );
                (frame.effects, (gap.as_nanos() / PERIOD.as_nanos()) as u32)
            })
            .collect()
    };
    let start = bed.host.now();
    bed.host.gpu_takes(BUDGET * 3);
    bed.host.run(Duration::from_secs(5));
    let costly = since(&bed, start);
    let slowed = costly
        .iter()
        .position(|(_, gap)| *gap > 1)
        .expect("its rate stayed whole");
    let effects: Vec<_> = costly[..slowed]
        .iter()
        .map(|(effects, _)| *effects)
        .collect();
    assert!(
        effects.is_sorted_by(|before, after| before >= after),
        "{effects:?}"
    );
    assert_eq!(effects.first(), Some(&Effects::Full));
    let least = *effects.last().expect("it was drawn");
    assert_eq!(least, Effects::None, "its rate fell before its effects");
    assert!(
        costly[slowed..]
            .iter()
            .all(|(effects, _)| *effects == Effects::None)
    );

    let cheaper = bed.host.now();
    bed.host.gpu_takes(Duration::ZERO);
    bed.host.run(Duration::from_millis(500));
    let soon = since(&bed, cheaper + PERIOD * 4);
    assert!(
        soon.iter().all(|(effects, _)| *effects == Effects::None),
        "its effects came back at once"
    );
    bed.host.run(Duration::from_secs(20));
    let last = *since(&bed, cheaper).last().expect("it is drawn");
    assert_eq!(last, (Effects::Full, 1), "it never got all back");
    // Each division of its rate was kept a second at least.
    let mut kept: Vec<(u32, Duration)> = Vec::new();
    for (_, gap) in costly.into_iter().chain(since(&bed, cheaper)) {
        match kept.last_mut() {
            Some((last, time)) if *last == gap => *time += PERIOD * gap,
            _ => kept.push((gap, PERIOD * gap)),
        }
    }
    let whole = |gap: &(u32, Duration)| gap.0 == 1 || gap.1 + PERIOD * 4 >= Duration::from_secs(1);
    assert!(kept.iter().all(whole), "its rate swung: {kept:?}");
    bed.end();
}

/// What the host measures of the guest's work leaves out its own, given just before; and the end of the
/// guest's work wakes a host at rest.
pub fn the_guests_work_is_timed_without_the_hosts<H, G>(way: Way)
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    let mut bed = Bed::<H, G>::new(way);
    let target = bed.open();
    let before = bed.host.shown(target).expect("it shows");
    let takes = Duration::from_millis(1);
    bed.host.gpu_takes(takes);
    bed.host.work_itself(Duration::from_millis(55));
    bed.act(target, Act::Change);
    bed.host.run(PERIOD);
    let wakes = bed.host.counts().wakes;
    bed.host.run(PERIOD * 4);
    assert_eq!(
        bed.host.shown(target),
        Some(before),
        "the queue has not come to it"
    );
    assert_eq!(
        bed.host.counts().wakes,
        wakes,
        "the host polls while the GPU works"
    );
    bed.host.run(PERIOD * 2);
    assert!(
        bed.host.shown(target).is_some_and(|shown| shown != before),
        "nothing woke the host"
    );
    let measured = bed.host.measured(target).expect("it was measured");
    let off = measured.abs_diff(takes);
    assert!(
        off <= takes / 2,
        "the guest's millisecond was measured {measured:?}"
    );
    bed.end();
}

/// The frames of `target` drawn into an image that held nothing.
pub(super) fn undefined(draws: &[(Frame, Result<Answer, crate::guest::Fault>)]) -> usize {
    let undefined = draws
        .iter()
        .filter(|draw| draw.0.image.contents == Contents::Undefined);
    undefined.count()
}

/// The last frame of `target`, which was drawn.
pub(super) fn last_frame<H, G>(bed: &Bed<H, G>, target: Target) -> Frame
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    let (frame, answer) = bed.record.draws(target).pop().expect("it was drawn");
    assert!(matches!(answer, Ok(Answer::Drawn { .. })), "{answer:?}");
    frame
}
