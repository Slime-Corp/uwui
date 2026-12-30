//! What uwui-x11 has the code of, and the files that hold it.

use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::library::Library;
use crate::write::{Chosen, write};

/// The variable of the environment that names the folder of the official descriptions. The development shell
/// sets it.
pub const FOLDER: &str = "UWUI_X11_XML";

/// What uwui-x11 has of each description: what Yuna's window manager uses, and what a connection needs. The types
/// that these name come with them.
pub const CHOSEN: &[Chosen] = &[
    Chosen {
        description: "xproto",
        types: &["SetupRequest", "SetupFailed", "SetupAuthenticate", "Setup"],
        requests: &[
            "CreateWindow",
            "ChangeWindowAttributes",
            "DestroyWindow",
            "MapWindow",
            "UnmapWindow",
            "ConfigureWindow",
            "InternAtom",
            "GetAtomName",
            "ChangeProperty",
            "DeleteProperty",
            "GetProperty",
            "SetSelectionOwner",
            "GetSelectionOwner",
            "ConvertSelection",
            "SendEvent",
            "SetInputFocus",
            "GetInputFocus",
            "QueryExtension",
            "KillClient",
        ],
        events: &[
            "KeymapNotify",
            "CreateNotify",
            "DestroyNotify",
            "UnmapNotify",
            "MapNotify",
            "MapRequest",
            "ReparentNotify",
            "ConfigureNotify",
            "ConfigureRequest",
            "CirculateNotify",
            "CirculateRequest",
            "PropertyNotify",
            "SelectionClear",
            "SelectionRequest",
            "SelectionNotify",
            "ClientMessage",
        ],
    },
    Chosen {
        description: "composite",
        types: &[],
        requests: &["QueryVersion", "RedirectSubwindows"],
        events: &[],
    },
    Chosen {
        description: "res",
        types: &[],
        requests: &["QueryVersion", "QueryClientIds"],
        events: &[],
    },
    Chosen {
        description: "sync",
        types: &[],
        requests: &["Initialize", "SetCounter", "CreateAlarm", "DestroyAlarm"],
        events: &["AlarmNotify"],
    },
    // Without it, a server takes the length of a longer request for 0, and its data for requests.
    Chosen {
        description: "bigreq",
        types: &[],
        requests: &["Enable"],
        events: &[],
    },
    // The ids that a client may take again, once it has used all of its own.
    Chosen {
        description: "xc_misc",
        types: &[],
        requests: &["GetVersion", "GetXIDRange"],
        events: &[],
    },
    Chosen {
        description: "xfixes",
        types: &[],
        requests: &[
            "QueryVersion",
            "SelectSelectionInput",
            "SetClientDisconnectMode",
        ],
        events: &["SelectionNotify"],
    },
];

/// Every official description in `folder`.
///
/// # Errors
///
/// In words, what kept a file from being read or understood.
pub fn library(folder: &Path) -> Result<Library, String> {
    let said = |path: &Path, why: &dyn std::fmt::Display| format!("{}: {why}", path.display());
    let entries = std::fs::read_dir(folder).map_err(|error| said(folder, &error))?;
    let mut paths = Vec::new();
    for entry in entries {
        paths.push(entry.map_err(|error| said(folder, &error))?.path());
    }
    paths.retain(|path| path.extension().is_some_and(|extension| extension == "xml"));
    paths.sort();
    let mut descriptions = Vec::new();
    for path in paths {
        let text = std::fs::read_to_string(&path).map_err(|error| said(&path, &error))?;
        descriptions.push(crate::read(&text).map_err(|error| said(&path, &error))?);
    }
    Library::new(descriptions)
}

/// Every file of the repository that this crate writes: its path from the repository's root, and what it holds.
///
/// # Errors
///
/// In words, what kept a description from being read, understood or written, or the code from being laid out.
pub fn generate() -> Result<Vec<(String, String)>, String> {
    let folder = std::env::var_os(FOLDER)
        .ok_or_else(|| format!("{FOLDER} is not set: `nix develop` sets it"))?;
    let files = write(&library(Path::new(&folder))?, CHOSEN)?;
    let lay_out = |(name, code): (String, String)| {
        let path = format!("crates/uwui-x11/{name}");
        Ok((path, lay_out(&code)?))
    };
    files.into_iter().map(lay_out).collect()
}

/// Code laid out as `cargo fmt` lays the repository's.
fn lay_out(code: &str) -> Result<String, String> {
    let failed = |error: std::io::Error| format!("rustfmt: {error}");
    let mut rustfmt = Command::new("rustfmt")
        .args(["--edition", "2024"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(failed)?;
    let mut input = rustfmt.stdin.take().ok_or("rustfmt takes nothing")?;
    // It writes nothing before it has read all: neither waits for the other.
    let given = input.write_all(code.as_bytes());
    drop(input);
    let output = rustfmt.wait_with_output().map_err(failed)?;
    if !output.status.success() {
        let why = String::from_utf8_lossy(&output.stderr);
        return Err(format!("rustfmt refused the code: {why}"));
    }
    given.map_err(failed)?;
    String::from_utf8(output.stdout).map_err(|error| format!("rustfmt: {error}"))
}
