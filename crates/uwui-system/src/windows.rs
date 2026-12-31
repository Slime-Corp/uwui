//! What the crates beside this one ask of a program's loop on Windows: no more than a moment of each turn, since Windows' own
//! threads and messages reach them without it.

use std::rc::{Rc, Weak};
use std::time::Duration;

use crate::System;

/// What has something to say to other programs once the program's loop goes on, as that it took what one of them gave.
pub trait Speaker {
    /// Whether the program gave it something to say, which the loop's next turn, due at once, says.
    fn has_to_speak(&self) -> bool;

    /// Says it, at [`System::speak`]. It asks nothing of the [`System`].
    fn speak(&self);
}

impl System {
    /// Has `speaker` speak at each turn of the program's loop, for as long as someone else holds it.
    pub fn heed(&self, speaker: &Rc<impl Speaker + 'static>) {
        let mut speakers = self.0.speakers.borrow_mut();
        speakers.retain(|each| each.strong_count() > 0);
        let speaker = Rc::downgrade(speaker);
        speakers.push(speaker);
    }

    /// How long from now to the next turn of the loop, its [`System::speak`], that nothing else would ask; none most of the time. It
    /// stays at zero while the program has something to say: a loop that never has it speak would turn without rest.
    #[must_use]
    pub fn due(&self) -> Option<Duration> {
        let speakers = self.0.speakers.borrow();
        speakers
            .iter()
            .filter_map(Weak::upgrade)
            .any(|each| each.has_to_speak())
            .then_some(Duration::ZERO)
    }

    /// Says what the program has to say to others, as that it took what one of them gave. The program's loop calls it at each turn,
    /// once its own work of the turn is done, before it draws, and only where it goes on: a program that ends has taken nothing.
    pub fn speak(&self) {
        for speaker in self.0.speakers.borrow().iter().filter_map(Weak::upgrade) {
            speaker.speak();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use crate::Identity;

    struct Says(Cell<u32>);

    impl Speaker for Says {
        fn has_to_speak(&self) -> bool {
            self.0.get() > 0
        }

        fn speak(&self) {
            self.0.set(0);
        }
    }

    #[test]
    fn a_turn_is_due_while_something_is_to_be_said_by_one_that_is_still_held() {
        let system = System::new(Identity::new("org.example.Test").expect("an identity"));
        system.speak();
        assert_eq!(system.due(), None);
        let speaker = Rc::new(Says(Cell::new(0)));
        system.heed(&speaker);
        assert_eq!(system.due(), None);
        speaker.0.set(1);
        assert_eq!(system.due(), Some(Duration::ZERO));
        system.speak();
        assert_eq!(system.due(), None);
        speaker.0.set(1);
        drop(speaker);
        assert_eq!(system.due(), None);
    }
}
