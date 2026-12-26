//! The figures of E1's prototype: `cargo run --release -p uwui-e1-widgets --example measure --
//! labels`, one name for each of the contract's steps that asks for figures.

mod allocations;
mod clips;
mod labels;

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
