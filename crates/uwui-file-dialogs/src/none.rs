//! A system on which this crate shows no window yet.

use uwui_system::System;

use crate::{Asked, Beginning, FileDialogError, Promise, Under};

pub(crate) fn show(_: &System, _: Beginning, _: Asked, _: Under, mut promise: Promise) {
    promise.tell(Err(FileDialogError::Unavailable));
}
