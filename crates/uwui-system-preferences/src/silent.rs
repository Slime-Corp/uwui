//! A system whose preferences are not read: it says nothing.

use std::time::Duration;

use crate::SystemPreferences;

#[derive(Debug)]
pub(crate) struct Platform;

impl Platform {
    pub(crate) fn start(_known: &SystemPreferences) -> Self {
        Self
    }

    pub(crate) fn read(&mut self) -> Option<SystemPreferences> {
        None
    }

    pub(crate) fn due(&self) -> Option<Duration> {
        None
    }
}
