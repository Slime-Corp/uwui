//! What each case stands on: a host, a watched guest, and what is checked as it ends.

use std::marker::PhantomData;
use std::time::Duration;

use super::{Act, Failure, GuestInCase, Held, HostInCase, Moment, Screen, Setup, Way};
use crate::device::TurnedOn;
use crate::guest::Target;
use crate::image::Size;
use crate::watch::{Record, Watched};

/// The time between two images of [`SCREEN`].
pub(super) const PERIOD: Duration = Duration::from_millis(10);
/// The screen of a case that does not say another.
pub(super) const SCREEN: Screen = Screen {
    period: PERIOD,
    size: Size {
        width: 320,
        height: 200,
    },
    scale: 1.0,
};
/// How long the GPU may work on one image.
pub(super) const BUDGET: Duration = Duration::from_millis(2);

/// A host and its guest, of whom what crosses is written down.
pub(super) struct Bed<H, G> {
    pub(super) host: H,
    pub(super) record: Record,
    pub(super) held: Held,
    guest: PhantomData<G>,
}

/// A GPU that offers all that `G` asks.
pub(super) fn all_offered<G: GuestInCase>() -> TurnedOn {
    let needs = G::needs();
    TurnedOn {
        version: needs.version,
        names: needs.required.into_iter().chain(needs.wanted).collect(),
    }
}

pub(super) fn setup<G: GuestInCase>(way: Way) -> Setup {
    Setup {
        way,
        real_clock: false,
        offered: all_offered::<G>(),
        limit: Duration::from_secs(60),
        budget: BUDGET,
    }
}

impl<H: HostInCase<Watched<G>>, G: GuestInCase> Bed<H, G> {
    pub(super) fn new(way: Way) -> Self {
        Self::with(setup::<G>(way), |_| {})
    }

    /// A bed whose guest is told `first` as it is made.
    pub(super) fn with(setup: Setup, first: impl FnOnce(&mut G) + Send + 'static) -> Self {
        let (record, held) = (Record::default(), Held::default());
        let host = {
            let (record, held) = (record.clone(), held.clone());
            H::new(setup, move || {
                let mut guest = G::new(held.clone());
                first(&mut guest);
                Watched::new(guest, record, held)
            })
        };
        Self {
            host,
            record,
            held,
            guest: PhantomData,
        }
    }

    pub(super) fn open_on(&mut self, screen: Screen) -> Target {
        self.host
            .open(screen, |guest, target| {
                guest.api(target, |guest| guest.open(target))
            })
            .expect("the GPU offers all that the guest asks, which was not given up")
    }

    /// Opens an interface, and waits until it shows and has nothing left to draw.
    pub(super) fn open(&mut self) -> Target {
        let target = self.open_on(SCREEN);
        self.host.run(PERIOD * 10);
        assert!(
            self.host.shown(target).is_some(),
            "the interface does not show"
        );
        target
    }

    pub(super) fn act(&mut self, target: Target, act: Act) {
        self.host.tell(target, move |guest| {
            guest.api(target, |guest| guest.act(target, act))
        });
    }

    pub(super) fn fail(&mut self, target: Target, failure: Failure, moment: Moment) {
        self.act(target, Act::Fail(failure, moment));
    }

    /// How many frames of `target` were drawn.
    pub(super) fn drawn(&self, target: Target) -> usize {
        let draws = self.record.draws(target);
        draws.iter().filter(|(_, answer)| answer.is_ok()).count()
    }

    /// Ends the case: no rule was broken, and nothing is left.
    pub(super) fn end(mut self) {
        self.host.end();
        let counts = self.host.counts();
        assert_eq!(counts.images, 0, "images of the host's are left");
        assert_eq!(
            self.held.count(),
            0,
            "objects of the guest's are left on the device"
        );
        self.end_without_the_guest();
    }

    /// Ends a case whose guest never comes back.
    pub(super) fn end_without_the_guest(self) {
        assert_eq!(
            self.record.broken(),
            Vec::<String>::new(),
            "rules of the contract are broken"
        );
        let below = self.host.counts().submissions;
        assert_eq!(
            below,
            self.record.submissions(),
            "work reached the queue around the door"
        );
    }
}
