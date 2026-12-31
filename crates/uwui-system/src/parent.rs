//! The program's windows, as those of the system's stand on them.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

/// One of the program's windows, for a window of the system's to stand on: above it, and closed with it.
///
/// uwui's desktop host gives one for each window of an application. A clone is the same window; it outlives it, and
/// says then that it closed.
#[derive(Clone, Debug)]
pub struct Parent(Rc<RefCell<State>>);

/// A window of the program's, as the host that opened it holds it: dropped as the window closes, which its
/// [`Parent`]s learn so.
///
/// A window has no name for other programs until one is asked: on Wayland, the compositor gives it a moment later. So the host
/// looks at [`is_awaited`](Self::is_awaited) at each turn of its loop, and [names](Self::name) the window once it can.
#[derive(Debug)]
pub struct ParentWindow(Rc<RefCell<State>>);

/// What names a window of the program's to the system.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum WindowName {
    /// As Linux's portals take it: `wayland:` and the handle that the compositor exports, or `x11:` and the window's number
    /// in hexadecimal.
    #[cfg(target_os = "linux")]
    Portal(String),
    /// Windows' handle of it, an `HWND`.
    #[cfg(windows)]
    Handle(isize),
}

impl fmt::Debug for WindowName {
    /// Not the name itself, with which another program could put a window over the program's.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("WindowName(..)")
    }
}

type Waiting = Box<dyn FnOnce(Option<WindowName>)>;

enum State {
    /// Without a name yet: what waits for one.
    Unnamed(Vec<Waiting>),
    /// Named; none where the system has no name for it.
    Named(Option<WindowName>),
    Closed,
}

impl Parent {
    /// Calls `then` with the window's name, at once where it is known; none where the system gives it none, and a window of the
    /// system's then stands alone. Where the window closes first, `then` is dropped without a call.
    pub fn once_named(&self, then: impl FnOnce(Option<WindowName>) + 'static) {
        let name = match &mut *self.0.borrow_mut() {
            State::Unnamed(waiting) => {
                waiting.push(Box::new(then));
                return;
            }
            State::Named(name) => name.clone(),
            State::Closed => return,
        };
        then(name);
    }

    /// Whether the window closed.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        matches!(*self.0.borrow(), State::Closed)
    }
}

impl ParentWindow {
    /// A window that opens, without a name yet.
    #[must_use]
    pub fn new() -> Self {
        Self(Rc::new(RefCell::new(State::Unnamed(Vec::new()))))
    }

    /// What a window of the system's stands on.
    #[must_use]
    pub fn parent(&self) -> Parent {
        Parent(Rc::clone(&self.0))
    }

    /// Whether something waits for the window's name.
    #[must_use]
    pub fn is_awaited(&self) -> bool {
        matches!(&*self.0.borrow(), State::Unnamed(waiting) if !waiting.is_empty())
    }

    /// Names the window, none where the system has no name for it: what waited goes on, before this returns.
    pub fn name(&self, name: Option<WindowName>) {
        let before = self.0.replace(State::Named(name.clone()));
        // Free again: what goes on may ask for another window.
        if let State::Unnamed(waiting) = before {
            for then in waiting {
                then(name.clone());
            }
        }
    }
}

impl Default for ParentWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for ParentWindow {
    fn drop(&mut self) {
        // What waited is dropped once the window is free, as above.
        let before = self.0.replace(State::Closed);
        drop(before);
    }
}

impl fmt::Debug for State {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unnamed(waiting) => write!(f, "Unnamed, {} waiting", waiting.len()),
            Self::Named(name) => write!(f, "Named({name:?})"),
            Self::Closed => f.write_str("Closed"),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    #[test]
    fn a_name_is_asked_once_somebody_waits_for_it_and_given_to_all() {
        let window = ParentWindow::new();
        assert!(
            !window.is_awaited(),
            "no name is asked of the system before"
        );
        let named = Rc::new(Cell::new(0));
        let count = |parent: &Parent| {
            let (named, again) = (Rc::clone(&named), parent.clone());
            parent.once_named(move |name| {
                assert_eq!(name, None);
                named.set(named.get() + 1);
                // The window is free to be asked again.
                again.once_named(|_| {});
            });
        };
        count(&window.parent());
        count(&window.parent());
        assert!(window.is_awaited() && named.get() == 0);
        window.name(None);
        assert_eq!(named.get(), 2);
        count(&window.parent());
        assert_eq!(named.get(), 3, "at once, from then on");
        assert!(!window.is_awaited());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_window_written_in_a_log_leaves_out_its_name() {
        let window = ParentWindow::new();
        window.name(Some(WindowName::Portal("wayland:secret".to_owned())));
        let written = format!("{window:?}");
        assert!(!written.contains("secret"), "{written}");
    }

    #[test]
    fn a_window_that_closes_lets_go_of_what_waited_for_its_name() {
        struct Told(Parent, Rc<Cell<bool>>);
        impl Drop for Told {
            fn drop(&mut self) {
                self.1.set(self.0.is_closed());
            }
        }
        let window = ParentWindow::new();
        let parent = window.parent();
        let closed = Rc::new(Cell::new(false));
        let told = Told(parent.clone(), Rc::clone(&closed));
        parent.once_named(move |_| panic!("not called: {}", told.1.get()));
        assert!(!parent.is_closed());
        drop(window);
        assert!(closed.get(), "dropped, and told why");
        parent.once_named(|_| panic!("it has no name any more"));
    }
}
