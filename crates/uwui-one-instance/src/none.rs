//! A system on which two starts do not meet through this crate yet.

use std::convert::Infallible;
use std::task::{Context, Poll};

use uwui_system::System;

use crate::{Alone, Claim, Patience, Start};

/// None is ever made.
#[derive(Debug)]
pub(crate) struct Starts(Infallible);

impl Starts {
    pub(crate) fn poll_next(&mut self, _: &mut Context<'_>) -> Poll<Option<Start>> {
        match self.0 {}
    }
}

pub(crate) fn claim(_: &System, _: Start, _: Patience) -> Claim {
    Claim::Alone(Alone::Unavailable)
}
