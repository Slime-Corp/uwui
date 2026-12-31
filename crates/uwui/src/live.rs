//! Live values: numbers that move at each frame, a level of sound, how far a song played, drawn without
//! running any of the program's code.
//!
//! Any thread writes one; the element that shows it reads it as its window draws, once a frame however many
//! times it was written, and is drawn again alone:
//!
//! ```
//! use uwui::live::LiveValue;
//! use uwui::tree::{Children, Element};
//!
//! fn meter(children: &mut Children<'_>) {
//!     let level = LiveValue::highest(0.0);
//!     let heard = level.clone();
//!     std::thread::spawn(move || heard.set(0.8));
//!     children.add("level", Element::progress(level), |_| {});
//! }
//! # let mut ui = uwui::tree::Ui::new(uwui::text::Fonts::new());
//! # let on = uwui::tree::RootSettings::on(uwui::host::TargetId::MAIN);
//! # let root = ui.add_root("main", on, |s| s);
//! # ui.view(root, meter);
//! ```
//!
//! A bar of progress alone shows one so far. What changes more than how an element is drawn, a text, a
//! class, follows a [signal](crate::signals).

use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering, fence};
use std::sync::{Arc, OnceLock};

use crate::tasks::woken::Woken;

/// A number that any thread writes and that an element reads as it is drawn: a handle, whose clones are the
/// same value.
#[derive(Clone)]
pub struct LiveValue {
    cell: Arc<Cell>,
}

struct Cell {
    /// The last value written, by its bits.
    last: AtomicU32,
    /// The highest written since it was last read, [`ordered`]; none for one that keeps the last alone.
    highest: Option<AtomicI32>,
    /// Whether it changed since it was last read.
    changed: AtomicBool,
    /// The interface that shows it, once one does.
    shown_by: OnceLock<Arc<Woken>>,
}

/// The bits of `value` as a whole number, in the order of the values; the same on its own result gives the
/// bits back.
fn ordered(bits: i32) -> i32 {
    bits ^ ((bits >> 31).cast_unsigned() >> 1).cast_signed()
}

/// Below every value.
const LOWEST: i32 = i32::MIN;

impl LiveValue {
    /// One that holds `value`, then the last written.
    #[must_use]
    pub fn new(value: f32) -> Self {
        Self::with(value, None)
    }

    /// One that shows the highest value written since the frame before, so that a meter misses no peak
    /// between two frames; the last written once nothing higher came. It holds `value` first. Shown in two
    /// windows, the peak is read by the first that draws: give the slower one a value of its own.
    #[must_use]
    pub fn highest(value: f32) -> Self {
        Self::with(value, Some(AtomicI32::new(LOWEST)))
    }

    fn with(value: f32, highest: Option<AtomicI32>) -> Self {
        Self {
            cell: Arc::new(Cell {
                last: AtomicU32::new(value.to_bits()),
                highest,
                changed: AtomicBool::new(false),
                shown_by: OnceLock::new(),
            }),
        }
    }

    /// Writes `value`, from any thread, which never waits for the interface and allocates nothing. The first
    /// value written since a window drew the last wakes the host, at the cost of its waker, a system call on
    /// a desktop; the interface draws it at its next frame. The others only write in memory. A value that is
    /// not a number is left out.
    pub fn set(&self, value: f32) {
        if value.is_nan() {
            return;
        }
        let bits = value.to_bits();
        if self.cell.last.swap(bits, Ordering::SeqCst) == bits {
            return;
        }
        if let Some(highest) = &self.cell.highest {
            highest.fetch_max(ordered(bits.cast_signed()), Ordering::SeqCst);
        }
        // Paired with `read`'s: either it reads this value, or this reads that it was read.
        fence(Ordering::SeqCst);
        if !self.cell.changed.swap(true, Ordering::SeqCst)
            && let Some(interface) = self.cell.shown_by.get()
        {
            interface.ask();
        }
    }

    /// The last value written.
    pub fn get(&self) -> f32 {
        f32::from_bits(self.cell.last.load(Ordering::SeqCst))
    }

    /// The value to draw now. One that keeps the highest is to be read again at the next frame, until it has
    /// come down to the last written.
    pub(crate) fn read(&self) -> f32 {
        self.cell.changed.store(false, Ordering::SeqCst);
        fence(Ordering::SeqCst);
        let highest = self.cell.highest.as_ref();
        let highest = highest.map(|highest| highest.swap(LOWEST, Ordering::SeqCst));
        let last = self.get();
        let Some(highest) = highest.filter(|&highest| highest != LOWEST) else {
            return last;
        };
        let highest = f32::from_bits(ordered(highest).cast_unsigned());
        if highest > last {
            self.cell.changed.store(true, Ordering::SeqCst);
            return highest;
        }
        last
    }

    /// Whether it changed since it was last read.
    pub(crate) fn has_changed(&self) -> bool {
        self.cell.changed.load(Ordering::SeqCst)
    }

    /// Has its changes wake `interface`, which shows it.
    ///
    /// # Panics
    ///
    /// Where another interface shows it.
    pub(crate) fn show_in(&self, interface: &Arc<Woken>) {
        let shown_by = self.cell.shown_by.get_or_init(|| Arc::clone(interface));
        assert!(
            Arc::ptr_eq(shown_by, interface),
            "a live value is shown by two interfaces, and wakes the first alone\n  fix: give each \
             interface a value of its own, and write both"
        );
    }

    /// Its place in memory, by which two are told apart.
    pub(crate) fn place(&self) -> *const () {
        Arc::as_ptr(&self.cell).cast()
    }

    pub(crate) fn is(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.cell, &other.cell)
    }
}

impl fmt::Debug for LiveValue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("LiveValue")
            .field(&self.get())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_order_of_the_bits_is_that_of_the_values() {
        let values = [
            f32::NEG_INFINITY,
            -2.5,
            -1.0,
            -0.0,
            0.0,
            1e-40,
            0.5,
            1.0,
            f32::INFINITY,
        ];
        let kept: Vec<i32> = values
            .map(|value| ordered(value.to_bits().cast_signed()))
            .to_vec();
        assert!(kept.is_sorted_by(|a, b| a < b), "{kept:?}");
        assert!(kept[0] > LOWEST);
        for (value, kept) in values.iter().zip(kept) {
            assert_eq!(
                f32::from_bits(ordered(kept).cast_unsigned()).to_bits(),
                value.to_bits()
            );
        }
    }

    #[test]
    fn the_highest_is_read_once_then_the_last() {
        let level = LiveValue::highest(0.0);
        for value in [0.2, 0.9, f32::NAN, 0.1] {
            level.set(value);
        }
        assert_eq!((level.read(), level.has_changed()), (0.9, true));
        assert_eq!((level.read(), level.has_changed()), (0.1, false));
        level.set(0.1);
        assert!(!level.has_changed(), "an equal value changes nothing");
    }
}
