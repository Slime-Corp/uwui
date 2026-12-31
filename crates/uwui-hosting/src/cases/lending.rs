//! What is lent, and the door to the queue.

use std::thread;

use super::bed::{Bed, PERIOD, SCREEN, all_offered, setup};
use super::{GuestInCase, HostInCase, NotOpened, Way};
use crate::device::{ApiVersion, Lacking};
use crate::door::{CommandBuffer, Refusal};
use crate::watch::{Event, Watched};

/// Each name that the guest requires is refused by that name where the GPU does not offer it, and so is
/// a version of Vulkan too old. Nothing is called, and the host goes on.
pub fn a_name_that_lacks_is_refused_by_its_name<H: HostInCase<Watched<G>>, G: GuestInCase>(
    way: Way,
) {
    let needs = G::needs();
    let mut offers = Vec::new();
    for name in &needs.required {
        let mut offered = all_offered::<G>();
        offered.names.retain(|offered| offered != name);
        offers.push((offered, None, vec![*name]));
    }
    let mut old = all_offered::<G>();
    old.version = ApiVersion { major: 1, minor: 0 };
    if old.version < needs.version {
        offers.push((old, Some(needs.version), Vec::new()));
    }
    assert!(
        !offers.is_empty(),
        "the guest requires nothing that a GPU may lack"
    );
    for (offered, version, names) in offers {
        let setup = super::Setup {
            offered,
            ..setup::<G>(way)
        };
        let mut bed = Bed::<H, G>::with(setup, |_| {});
        let refused = bed.host.open(SCREEN, |guest, target| {
            guest.api(target, |guest| guest.open(target));
        });
        assert_eq!(refused, Err(NotOpened::Lacking(Lacking { version, names })));
        bed.host.draw_itself(true);
        bed.host.run(PERIOD * 10);
        assert!(bed.host.counts().own_frames >= 9, "the host stopped");
        assert_eq!(bed.record.events(), [], "the guest was called");
        bed.end();
    }
}

/// All that the guest requires, and what it wants that the GPU offers, is turned on, and nothing that the
/// GPU does not offer: it takes the device, and its image shows. Before the first interface opens, nothing
/// is lent.
pub fn what_the_gpu_offers_is_turned_on<H: HostInCase<Watched<G>>, G: GuestInCase>(way: Way) {
    let needs = G::needs();
    for wanted in [true, false] {
        let mut setup = setup::<G>(way);
        if !wanted {
            setup.offered.names.clone_from(&needs.required);
        }
        let offered = setup.offered.names.clone();
        let mut bed = Bed::<H, G>::with(setup, |_| {});
        bed.host.run(PERIOD * 5);
        assert_eq!(
            bed.record.events(),
            [],
            "the guest was called before an interface opened"
        );
        bed.open();
        let lent = bed
            .record
            .events()
            .into_iter()
            .find_map(|event| match event {
                Event::Lent(turned_on, answer) => Some((turned_on, answer)),
                _ => None,
            });
        let (turned_on, answer) = lent.expect("an interface shows on no device");
        assert_eq!(answer, Ok(()));
        let asked = needs.required.iter().chain(&needs.wanted);
        for name in asked.filter(|name| offered.contains(name)) {
            assert!(
                turned_on.names.contains(name),
                "{name} is offered, and not turned on"
            );
        }
        for name in &turned_on.names {
            assert!(
                offered.contains(name),
                "{name} is said turned on, and not offered"
            );
        }
        bed.end();
    }
}

/// The door of a device that was taken back is closed for good: a thread of the guest's that comes back
/// draws nothing.
pub fn a_closed_door_refuses_a_thread_that_comes_back<H, G>(way: Way)
where
    H: HostInCase<Watched<G>>,
    G: GuestInCase,
{
    let mut bed = Bed::<H, G>::new(way);
    bed.open();
    bed.host.refuse_submissions(Refusal::Driver(-1), 1);
    let target = bed.open_on(SCREEN);
    bed.host.run(PERIOD * 10);
    assert!(bed.host.shown(target).is_some());
    let doors = bed.record.doors();
    assert_eq!(doors.len(), 2, "the GPU half was not made again");
    let before = (doors[0].last(), bed.host.counts().submissions);
    let old = doors[0].clone();
    let late = thread::spawn(move || old.submit(&[CommandBuffer(0)]));
    assert_eq!(
        late.join().expect("a door never panics"),
        Err(Refusal::Closed)
    );
    assert_eq!((doors[0].last(), bed.host.counts().submissions), before);
    assert!(
        doors[0].reached(before.0),
        "a closed door answers what is reached"
    );
    bed.end();
}
