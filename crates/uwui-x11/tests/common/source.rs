//! Random numbers and bytes, for the tests of every message.
//!
//! They come from a seed, new at each run, printed when a case fails: `UWUI_X11_SEED=<seed>` replays it.

use std::time::{SystemTime, UNIX_EPOCH};

/// Random numbers, and bytes that messages borrow.
pub struct Source<'p> {
    state: u64,
    pool: &'p [u8],
}

/// Gives `judge` random values, from the seed that the environment says or a new one, which a failure prints.
pub fn with_source(judge: impl FnOnce(&mut Source<'_>)) {
    let seed = std::env::var("UWUI_X11_SEED").map_or_else(
        |_| {
            let now = SystemTime::now().duration_since(UNIX_EPOCH);
            let now = now.expect("the clock is past 1970");
            now.as_nanos() as u64
        },
        |seed| seed.parse().expect("UWUI_X11_SEED is a number"),
    );
    // Shown by a test that fails alone.
    println!("UWUI_X11_SEED={seed}");
    let mut numbers = Source {
        // Xorshift stays at 0 for ever.
        state: seed | 1,
        pool: &[],
    };
    let pool: Vec<u8> = (0..4096).map(|_| numbers.number() as u8).collect();
    judge(&mut Source {
        state: numbers.state,
        pool: &pool,
    });
}

impl<'p> Source<'p> {
    pub fn number(&mut self) -> u64 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 7;
        self.state ^= self.state << 17;
        // The high bits are the more random.
        self.state.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 16
    }

    pub fn below(&mut self, limit: usize) -> usize {
        (self.number() % limit as u64) as usize
    }

    pub fn bytes(&mut self, count: usize) -> &'p [u8] {
        let start = self.below(self.pool.len() - count + 1);
        &self.pool[start..][..count]
    }
}
