//! A system on which this crate shows nothing yet.

use std::task::{Context, Poll};

use uwui_system::{Promise, System};

use crate::{Asked, Press, Shown};

#[derive(Debug)]
pub(crate) struct Desk;

impl Desk {
    pub(crate) fn new(_: &System, _: String) -> Self {
        Self
    }

    /// What `promise` was made with is given as it goes.
    pub(crate) fn show(&self, _: String, _: Asked, _: Promise<Shown>) {}

    pub(crate) fn withdraw(&self, _: &str) {}

    pub(crate) fn poll_pressed(&self, _: &mut Context<'_>) -> Poll<Press> {
        Poll::Pending
    }
}
