//! uwui-x11's code is what the official descriptions say today.
//!
//! On Linux alone, where the development shell, which CI runs in, holds the descriptions.
#![cfg(target_os = "linux")]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use uwui_x11_generator::{FOLDER, generate, library};

/// Every file under `folder`.
fn files(folder: &Path, into: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).expect("the folder is read") {
        let path = entry.expect("the folder is read").path();
        if path.is_dir() {
            files(&path, into);
        } else {
            into.push(path);
        }
    }
}

#[test]
fn the_repository_holds_what_the_generator_writes_and_nothing_else() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let written: BTreeMap<_, _> = generate().unwrap().into_iter().collect();
    for (path, code) in &written {
        let kept = std::fs::read_to_string(root.join(path)).unwrap_or_default();
        assert!(
            kept == *code,
            "`{path}` is not what the generator writes: run `cargo run -p uwui-x11-generator`"
        );
    }
    let mut kept = Vec::new();
    files(&root.join("crates/uwui-x11/src/protocol"), &mut kept);
    for path in kept {
        let path = path.strip_prefix(&root).unwrap().to_str().unwrap();
        assert!(written.contains_key(path), "nothing writes `{path}`");
    }
}

/// Every one, those that uwui-x11 has nothing of included: a new extension meets a reader that knows it.
#[test]
fn every_official_description_is_understood_whole() {
    let folder = std::env::var_os(FOLDER).expect("`nix develop` names the descriptions' folder");
    let folder = Path::new(&folder);
    let library = library(folder).unwrap();
    let mut paths = Vec::new();
    files(folder, &mut paths);
    paths.retain(|path| path.extension().is_some_and(|extension| extension == "xml"));
    assert!(paths.len() >= 32, "{paths:?}");
    for path in paths {
        let name = path.file_stem().unwrap().to_str().unwrap();
        assert!(library.description(name).is_some(), "{name}");
    }
}
