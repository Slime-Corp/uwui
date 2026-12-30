//! Writes uwui-x11's code of X11's messages from the official descriptions.
//!
//! `cargo run -p uwui-x11-generator`, from anywhere in the repository, in the development shell.

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (path, code) in uwui_x11_generator::generate()? {
        let (path, whole) = (root.join(&path), root.join(path + ".new"));
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)
                .map_err(|error| format!("{}: {error}", folder.display()))?;
        }
        // Renamed once it is whole, so that a run cut short leaves no half of a file.
        std::fs::write(&whole, code)
            .and_then(|()| std::fs::rename(&whole, &path))
            .map_err(|error| format!("{}: {error}", path.display()))?;
    }
    Ok(())
}
