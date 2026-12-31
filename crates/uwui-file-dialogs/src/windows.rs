//! Windows: its own window that chooses files, `IFileOpenDialog` and `IFileSaveDialog`.
//!
//! Such a window holds the thread that shows it until the person chose. So each has a thread of its own, which ends with it.

use std::borrow::Cow;
use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Component, Path, PathBuf, Prefix};
use std::thread;

use uwui_system::System;
use windows::Win32::Foundation::ERROR_CANCELLED;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance,
    CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::Win32::UI::Shell::{
    FOS_ALLOWMULTISELECT, FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR, FOS_PICKFOLDERS, FileOpenDialog,
    FileSaveDialog, IFileDialog, IFileOpenDialog, IFileSaveDialog, IShellItem,
    SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
};
use windows::core::{Interface, PCWSTR, Result};

use crate::answer::Chosen;
use crate::{Asked, FileDialog, FileDialogError, Promise};

pub(crate) fn show(_: &System, dialog: FileDialog, asked: Asked, mut promise: Promise) {
    // Dropped with the thread, whether it starts, answers or panics.
    promise.tell(Err(FileDialogError::Refused(
        "no thread to show the window that chooses files".into(),
    )));
    let started = thread::Builder::new()
        .name("uwui-file-dialog".to_owned())
        .spawn(move || {
            promise.tell(Err(FileDialogError::Gone));
            promise.tell(choose(&dialog, &asked));
        });
    if let Err(error) = started {
        tracing::warn!(%error, "no thread to show the window that chooses files");
    }
}

/// Shows the window, and waits for the person.
fn choose(dialog: &FileDialog, asked: &Asked) -> Chosen {
    match run(dialog, asked) {
        Ok(files) => Ok(Some(files)),
        Err(error) if error.code() == ERROR_CANCELLED.to_hresult() => Ok(None),
        Err(error) => Err(FileDialogError::Refused(Box::new(error))),
    }
}

fn run(dialog: &FileDialog, asked: &Asked) -> Result<Vec<PathBuf>> {
    // Left last, once every object made in it is gone: what is declared first is dropped last.
    let _apartment = Apartment::enter()?;
    let window = make(asked)?;
    set_up(&window, dialog, asked)?;
    #[expect(unsafe_code, reason = "a call of COM")]
    // SAFETY: the object lives on this thread, in the apartment that it entered. No window owns this one.
    unsafe { window.Show(None) }?;
    let several = match asked {
        Asked::Files => Some(window.cast::<IFileOpenDialog>()?),
        _ => None,
    };
    let Some(several) = several else {
        #[expect(unsafe_code, reason = "a call of COM")]
        // SAFETY: as above; it answered `Show`.
        let item = unsafe { window.GetResult() }?;
        return Ok(vec![path(&item)?]);
    };
    #[expect(unsafe_code, reason = "calls of COM")]
    // SAFETY: as above, and each number is below the count.
    unsafe {
        let items = several.GetResults()?;
        (0..items.GetCount()?)
            .map(|at| path(&items.GetItemAt(at)?))
            .collect()
    }
}

fn make(asked: &Asked) -> Result<IFileDialog> {
    #[expect(unsafe_code, reason = "calls of COM")]
    // SAFETY: the thread entered an apartment. Each class is asked for the interface that Windows documents for it.
    unsafe {
        if matches!(asked, Asked::Save(_)) {
            let window: IFileSaveDialog =
                CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?;
            window.cast()
        } else {
            let window: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            window.cast()
        }
    }
}

fn set_up(window: &IFileDialog, dialog: &FileDialog, asked: &Asked) -> Result<()> {
    // Files alone, not what the shell shows as such; and the program's current folder stays.
    let mut options = FOS_FORCEFILESYSTEM | FOS_NOCHANGEDIR;
    match asked {
        Asked::File | Asked::Save(_) => {}
        Asked::Files => options |= FOS_ALLOWMULTISELECT,
        Asked::Folder => options |= FOS_PICKFOLDERS,
    }
    let title = dialog
        .title
        .as_ref()
        .map(|title| wide(OsStr::new(title.as_str())));
    let name = match asked {
        Asked::Save(Some(name)) => Some(wide(OsStr::new(&allowed(name)))),
        _ => None,
    };
    #[expect(unsafe_code, reason = "calls of COM")]
    // SAFETY: the object lives on this thread, and each text ends with a zero and outlives the call that copies it.
    unsafe {
        window.SetOptions(window.GetOptions()? | options)?;
        if let Some(title) = &title {
            window.SetTitle(PCWSTR(title.as_ptr()))?;
        }
        if let Some(name) = &name {
            window.SetFileName(PCWSTR(name.as_ptr()))?;
        }
    }
    let folder = dialog.folder.as_ref().filter(|folder| folder.is_absolute());
    if let Some(folder) = folder {
        let folder = wide(&plain(folder));
        #[expect(unsafe_code, reason = "calls of COM and of the shell")]
        // SAFETY: as above.
        let set = unsafe {
            SHCreateItemFromParsingName::<_, _, IShellItem>(PCWSTR(folder.as_ptr()), None)
                .and_then(|item| window.SetFolder(&item))
        };
        if let Err(error) = set {
            tracing::debug!(%error, "the window that chooses files opens in another folder");
        }
    }
    Ok(())
}

/// The path of `item`, a file or a folder.
fn path(item: &IShellItem) -> Result<PathBuf> {
    #[expect(unsafe_code, reason = "calls of COM")]
    // SAFETY: the item lives on this thread. The text that it gives ends with a zero, is read before it is freed, and is this
    // program's to free, once.
    unsafe {
        let text = item.GetDisplayName(SIGDN_FILESYSPATH)?;
        let path = PathBuf::from(OsString::from_wide(text.as_wide()));
        CoTaskMemFree(Some(text.as_ptr().cast()));
        Ok(path)
    }
}

/// `text` as Windows takes it, a zero after it.
fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain([0]).collect()
}

/// `folder` without the `\\?\` that Rust's canonical paths begin with, on a disk or on a share, and that the shell does not read.
fn plain(folder: &Path) -> Cow<'_, OsStr> {
    let whole = folder.as_os_str();
    let Some(text) = whole.to_str() else {
        return whole.into();
    };
    let kind = match folder.components().next() {
        Some(Component::Prefix(prefix)) => Some(prefix.kind()),
        _ => None,
    };
    let plain = match kind {
        Some(Prefix::VerbatimDisk(_)) => text.strip_prefix(r"\\?\").map(Cow::from),
        Some(Prefix::VerbatimUNC(..)) => text
            .get(r"\\?\UNC\".len()..)
            .map(|share| format!(r"\\{share}").into()),
        _ => None,
    };
    match plain {
        Some(Cow::Borrowed(plain)) => Cow::Borrowed(OsStr::new(plain)),
        Some(Cow::Owned(plain)) => Cow::Owned(plain.into()),
        None => whole.into(),
    }
}

/// `name` without what no name holds on Windows, or means something else there: `a.txt:b` names a stream of `a.txt`, and
/// `%TEMP%.txt` a file of another folder, since the window puts a variable's value in its place.
fn allowed(name: &str) -> String {
    let name = name.replace(['<', '>', ':', '"', '|', '?', '*'], "_");
    // One alone names no variable: `100%.txt` stays.
    if name.matches('%').count() > 1 {
        name.replace('%', "_")
    } else {
        name
    }
}

/// COM's apartment of this thread, in which the window lives.
struct Apartment;

impl Apartment {
    fn enter() -> Result<Self> {
        #[expect(unsafe_code, reason = "a call of COM")]
        // SAFETY: the thread is this crate's own and new: nothing chose another kind of apartment for it.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.ok()?;
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        #[expect(unsafe_code, reason = "a call of COM")]
        // SAFETY: it answers the call that entered, on the same thread, which `Apartment` never leaves.
        unsafe {
            CoUninitialize();
        }
    }
}

#[cfg(test)]
mod tests;
