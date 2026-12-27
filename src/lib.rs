//! What both programs share: the same items, the same loop, the same measures.
use std::time::{Duration, Instant};
pub const W: u32 = 1024;
pub const H: u32 = 2304;
pub const ITEMS: usize = 2000;
pub const DRAWS: usize = 40;
pub const BYTES: usize = ITEMS * 48;

pub fn items(frame: u32) -> Vec<f32> {
    let mut out = Vec::with_capacity(ITEMS * 12);
    for i in 0..ITEMS {
        let x = ((i * 37) % 940) as f32;
        let y = ((i * 113 + frame as usize) % 2260) as f32;
        let c = (i % 7) as f32 / 7.0;
        out.extend([x, y, 80.0, 40.0, c, 0.5, 1.0 - c, 0.8, 8.0, 0.0, 0.0, 0.0]);
    }
    out
}
pub fn scissor(draw: usize) -> [u32; 4] {
    [(draw % 8) as u32, 0, W - 8, H]
}
pub trait Gpu {
    /// Records and submits; then waits for the GPU. Gives the time to submit.
    fn frame(&mut self, items: &[f32]) -> Duration;
    fn pixels(&mut self) -> Vec<u8>;
}
fn cpu() -> Duration {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: `t` is a valid timespec to write to.
    unsafe { libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID, &mut t) };
    Duration::new(t.tv_sec as u64, t.tv_nsec as u32)
}
fn kb(file: &str, key: &str) -> u64 {
    std::fs::read_to_string(file).unwrap_or_default().lines().find(|l| l.starts_with(key))
        .and_then(|l| l.split_whitespace().nth(1)?.parse().ok()).unwrap_or(0)
}
fn median(mut v: Vec<f64>, q: f64) -> f64 {
    v.sort_by(f64::total_cmp);
    v[((v.len() - 1) as f64 * q) as usize]
}
pub fn run(name: &str, open: impl FnOnce() -> (Box<dyn Gpu>, String)) {
    let start = Instant::now();
    let (mut gpu, adapter) = open();
    let opened = start.elapsed();
    gpu.frame(&items(0));
    let first = start.elapsed();
    let start_cpu = cpu();
    let us = |d: Duration| d.as_secs_f64() * 1e6;
    print!("{name}\t{adapter}\topen_ms={:.1}\tfirst_ms={:.1}\tstart_cpu_ms={:.1}", us(opened) / 1e3, us(first) / 1e3, us(start_cpu) / 1e3);
    if std::env::args().any(|a| a == "start") {
        println!();
        return;
    }
    if let Some(path) = std::env::args().skip_while(|a| a != "image").nth(1) {
        std::fs::write(path, gpu.pixels()).unwrap();
        println!();
        return;
    }
    let data: Vec<_> = (0..16).map(items).collect();
    // As an application animates: 120 frames a second.
    let step = Duration::from_nanos(8_333_333);
    let (mut submit, from) = (Vec::new(), cpu());
    let mut due = Instant::now();
    for f in 0..600 {
        submit.push(us(gpu.frame(&data[f % 16])));
        due += step;
        std::thread::sleep(due.saturating_duration_since(Instant::now()));
    }
    let paced = us(cpu() - from) / 600.0;
    print!("\tpaced_submit_us={:.0}\tpaced_submit_p99={:.0}\tpaced_cpu_us={paced:.0}", median(submit.clone(), 0.5), median(submit, 0.99));
    // As fast as it goes.
    let (mut submit, mut whole, from) = (Vec::new(), Vec::new(), cpu());
    for f in 0..1500 {
        let t = Instant::now();
        submit.push(us(gpu.frame(&data[f % 16])));
        whole.push(us(t.elapsed()));
    }
    let fast = us(cpu() - from) / 1500.0;
    println!("\tfast_submit_us={:.0}\tfast_frame_us={:.0}\tfast_cpu_us={fast:.0}\tpss_mb={:.1}\trss_mb={:.1}\tanon_mb={:.1}",
        median(submit, 0.5), median(whole, 0.5),
        kb("/proc/self/smaps_rollup", "Pss:") as f64 / 1024.0,
        kb("/proc/self/status", "VmRSS:") as f64 / 1024.0,
        kb("/proc/self/status", "RssAnon:") as f64 / 1024.0);
}
