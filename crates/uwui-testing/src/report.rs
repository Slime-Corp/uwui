//! What a test leaves for who reads its failure: the interface as text, and each window's picture.

use std::fmt::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use crate::{Program, kept_from_agents, tree};

/// The environment variable that has every test tell its interface as text and its windows' pictures as
/// it ends, those that pass too, where it is not empty: `UWUI_TEST_REPORT=1 cargo test -- --nocapture`.
pub const REPORT_ENV_VAR: &str = "UWUI_TEST_REPORT";

/// Tells what `program` shows, as its test ends, where the test fails or [`REPORT_ENV_VAR`] asks.
pub(crate) fn at_the_end(program: &impl Program) {
    let asked = std::env::var_os(REPORT_ENV_VAR).is_some_and(|value| !value.is_empty());
    if !std::thread::panicking() && !asked {
        return;
    }
    let name = name_of_the_test();
    // The panic that failed the test may have left the interface half changed. A second one, out of a
    // drop, would abort the process and hide the first.
    let told = catch_unwind(AssertUnwindSafe(|| report(program, &name, &directory())));
    match told {
        Ok(told) => eprint!("{told}"),
        Err(_) => eprintln!("the interface of {name} cannot be read after its panic"),
    }
}

/// The report of the test `name`, its pictures written in `directory`.
pub(crate) fn report(program: &impl Program, name: &str, directory: &Path) -> String {
    let windows = program.windows();
    let mut told = format!("\nwhat {name} shows:\n");
    told.push_str(&tree::text(program.ui(), &windows));
    let kept = kept_from_agents(program.ui());
    if !kept.is_empty() {
        let _ = writeln!(told, "actions that no agent may run: {}", kept.join(", "));
    }
    for window in windows {
        let number = window.target.0;
        let path = directory.join(format!("{}-{number}.png", file_name(name)));
        let written = program.picture(window.target).and_then(|picture| {
            std::fs::create_dir_all(directory)
                .and_then(|()| picture.save(&path))
                .map_err(|error| format!("{} is not written: {error}", path.display()))
        });
        // A `String` takes every write.
        let _ = match written {
            Ok(()) => writeln!(told, "picture of window {number}: {}", path.display()),
            Err(cause) => writeln!(told, "no picture of window {number}: {cause}"),
        };
    }
    told
}

/// The test's name: its thread's, as the harness of Rust's tests names it. Where that runs its tests on
/// the main thread, one at a time, a number tells them apart.
fn name_of_the_test() -> String {
    static UNNAMED: AtomicU32 = AtomicU32::new(1);
    let thread = std::thread::current();
    match thread.name() {
        Some(name) if name != "main" => name.to_owned(),
        _ => format!("test {}", UNNAMED.fetch_add(1, Ordering::Relaxed)),
    }
}

/// The name of the tests' program, without the hash that Cargo ends it with.
fn program_name() -> Option<String> {
    let program = std::env::current_exe().ok()?;
    let stem = program.file_stem()?.to_str()?;
    Some(
        stem.rsplit_once('-')
            .map_or(stem, |(name, _)| name)
            .to_owned(),
    )
}

/// Where the pictures go: `uwui-tests` in Cargo's own directory, which `cargo clean` empties, else in
/// the system's temporary one; a directory there for each of the tests' programs, whose tests may share
/// a name.
fn directory() -> PathBuf {
    // Cargo marks its directory so for the programs that keep copies, wherever it lies.
    let built = std::env::current_exe().ok().and_then(|program| {
        let cargos = |directory: &&Path| directory.join("CACHEDIR.TAG").exists();
        program.ancestors().find(cargos).map(Path::to_owned)
    });
    built
        .unwrap_or_else(std::env::temp_dir)
        .join("uwui-tests")
        .join(program_name().unwrap_or_default())
}

/// The name of a test, `module::test`, as a file's on every system.
fn file_name(name: &str) -> String {
    name.replace("::", "-")
        .chars()
        .map(|c| match c {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '-' | '_' => c,
            _ => '_',
        })
        .collect()
}
