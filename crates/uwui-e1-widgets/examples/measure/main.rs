//! The figures of E1's prototype: `cargo run --release -p uwui-e1-widgets --example measure --
//! labels`, one name for each of the contract's steps that asks for figures.

mod allocations;
mod cases;
mod clips;
mod draws;
mod feeds;
mod labels;
mod moved;

use std::time::{Duration, Instant};

#[global_allocator]
static ALLOCATOR: allocations::Counting = allocations::Counting;

fn main() {
    let load = std::fs::read_to_string("/proc/loadavg").unwrap_or_default();
    println!("load before: {}", load.trim());
    for asked in std::env::args().skip(1) {
        match asked.as_str() {
            "labels" => labels::run(),
            "clips" => clips::run(),
            "cases" => cases::run(),
            "feeds" => feeds::run(),
            "moved" => moved::run(),
            other => println!("no figures called {other}"),
        }
    }
    let load = std::fs::read_to_string("/proc/loadavg").unwrap_or_default();
    println!("load after: {}", load.trim());
}

fn timed<T>(run: impl FnOnce() -> T) -> (T, Duration) {
    let before = Instant::now();
    let done = run();
    (done, before.elapsed())
}

/// The median and the 90th percentile, in milliseconds.
fn shares(times: &mut [Duration]) -> [f64; 2] {
    times.sort_unstable();
    [0.5, 0.9].map(|share| {
        let at = ((times.len() - 1) as f64 * share).round() as usize;
        times[at].as_secs_f64() * 1e3
    })
}

/// Gives each text its font by a sheet, as a program does: a root's does not reach what it holds.
fn set_font(ui: &mut uwui::tree::Ui) {
    let text = "everything {\n    select\n    text { style { fonts \"Noto Sans\"; }; }\n}\n";
    let sheet = uwui::theme::StyleSheet::from_text("measure.style.kdl", text);
    ui.set_style(&[sheet], &[]).expect("a sheet");
}

fn fonts() -> uwui::text::Fonts {
    let mut fonts = uwui::text::Fonts::new();
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../uwui/tests/fonts/NotoSans.ttf"
    );
    fonts
        .register(std::fs::read(path).expect("the tests' font"))
        .expect("a font");
    fonts
}
