//! What a person chose, awaited.

use std::path::PathBuf;
use std::pin::Pin;
use std::task::{Context, Poll, ready};

use crate::FileDialogError;

/// The files that were chosen, none where the person chose nothing.
pub(crate) type Chosen = Result<Option<Vec<PathBuf>>, FileDialogError>;

/// Gives an [`Answer`] what it awaits, as it is dropped.
pub(crate) type Promise = uwui_system::Promise<Chosen>;

/// What the person chose, once they did: a future for a task of the program's, on any executor.
///
/// It gives none where they closed the window without choosing. The window is asked for from the call that gave this, whether or
/// not it is awaited yet; one [over](crate::FileDialog::over) a window of the program's, once the host has named that one. Dropped, it gives up the answer, and leaves the window to the person.
#[derive(Debug)]
#[must_use = "what the person chose is lost"]
pub struct Answer<T> {
    chosen: uwui_system::Answer<Chosen>,
    take: fn(Vec<PathBuf>) -> Option<T>,
}

/// An answer of which `take` keeps what was asked, and what gives it, which says `unless` if nothing else is told.
pub(crate) fn promise<T>(
    unless: FileDialogError,
    take: fn(Vec<PathBuf>) -> Option<T>,
) -> (Promise, Answer<T>) {
    let (promise, chosen) = uwui_system::promise(Err(unless));
    (promise, Answer { chosen, take })
}

impl<T> Future for Answer<T> {
    /// What was chosen, or none where the person closed the window.
    type Output = Result<Option<T>, FileDialogError>;

    /// # Panics
    ///
    /// Once it gave the answer, as any future may.
    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        let chosen = ready!(Pin::new(&mut self.chosen).poll(context));
        Poll::Ready(match chosen {
            Ok(Some(files)) => match (self.take)(files) {
                Some(files) => Ok(Some(files)),
                None => Err(FileDialogError::Unreadable),
            },
            Ok(None) => Ok(None),
            Err(error) => Err(error),
        })
    }
}
