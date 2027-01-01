//! A system on which this crate shows nothing yet.

use std::task::{Context, Poll};

use uwui_system::System;

use crate::{Icon, Press};

#[derive(Debug)]
pub(crate) struct Desk {
    program: String,
}

impl Desk {
    pub(crate) fn new(_: &System, program: String) -> Self {
        Self { program }
    }

    pub(crate) fn program(&self) -> &str {
        &self.program
    }

    #[expect(clippy::unused_self, reason = "as on the other systems")]
    pub(crate) fn show(&self, _: Icon) {}

    #[expect(clippy::unused_self, reason = "as on the other systems")]
    pub(crate) fn hide(&self) {}

    #[expect(clippy::unused_self, reason = "as on the other systems")]
    pub(crate) fn is_shown(&self) -> bool {
        false
    }

    #[expect(clippy::unused_self, reason = "as on the other systems")]
    pub(crate) fn poll_pressed(&self, _: &mut Context<'_>) -> Poll<Press> {
        Poll::Pending
    }
}
