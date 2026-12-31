//! A system on which this crate shows no window yet.

use uwui_system::System;

use crate::{Asked, FileDialog, FileDialogError, Promise};

pub(crate) fn show(_: &System, _: FileDialog, _: Asked, mut promise: Promise) {
    promise.tell(Err(FileDialogError::Unavailable));
}
