use serde::{Deserialize, Serialize};

/// Mean squared difference between probability and outcome.
pub fn brier(p: &[f64], y: &[bool]) -> f64 {
    let sum: f64 = p
        .iter()
        .zip(y)
        .map(|(p, &y)| {
            let d = p - f64::from(u8::from(y));
            d * d
        })
        .sum();
    sum / p.len().max(1) as f64
}

pub fn log_loss(p: &[f64], y: &[bool]) -> f64 {
    let sum: f64 = p
        .iter()
        .zip(y)
        .map(|(p, &y)| {
            let p = p.clamp(1e-12, 1.0 - 1e-12);
            -libm::log(if y { p } else { 1.0 - p })
        })
        .sum();
    sum / p.len().max(1) as f64
}

/// Share of the reference's error that is removed: 1 is perfect, 0 no better.
pub fn skill(score: f64, reference: f64) -> f64 {
    if reference > 0.0 {
        1.0 - score / reference
    } else {
        0.0
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReliabilityBin {
    pub from: f64,
    pub to: f64,
    pub rows: usize,
    pub mean_forecast: f64,
    pub observed: f64,
}

/// Forecast against observed frequency, in bins that are fine near zero.
pub fn reliability(p: &[f64], y: &[bool]) -> Vec<ReliabilityBin> {
    const EDGES: [f64; 11] = [0.0, 0.01, 0.02, 0.05, 0.1, 0.2, 0.3, 0.5, 0.7, 0.9, 1.0];
    let mut bins = [(0usize, 0.0f64, 0usize); 10];
    for (&p, &y) in p.iter().zip(y) {
        let i = EDGES[1..10].iter().take_while(|&&e| p >= e).count();
        bins[i].0 += 1;
        bins[i].1 += p;
        bins[i].2 += usize::from(y);
    }
    bins.iter()
        .enumerate()
        .filter(|(_, b)| b.0 > 0)
        .map(|(i, &(rows, sum, events))| ReliabilityBin {
            from: EDGES[i],
            to: EDGES[i + 1],
            rows,
            mean_forecast: sum / rows as f64,
            observed: events as f64 / rows as f64,
        })
        .collect()
}

/// A small seeded generator, so resampling is reproducible everywhere.
pub struct SplitMix64(pub u64);

impl SplitMix64 {
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Uniform in `[0, 1)`.
    pub fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// 95% interval of the skill by resampling blocks of consecutive weeks.
/// Each week is `(model squared error, reference squared error)`.
pub fn bootstrap_skill(weeks: &[(f64, f64)], block: usize, reps: usize, seed: u64) -> (f64, f64) {
    let blocks: Vec<(f64, f64)> = weeks
        .chunks(block.max(1))
        .map(|c| c.iter().fold((0.0, 0.0), |a, w| (a.0 + w.0, a.1 + w.1)))
        .collect();
    if blocks.is_empty() || reps == 0 {
        return (0.0, 0.0);
    }
    let mut rng = SplitMix64(seed);
    let mut draws: Vec<f64> = (0..reps)
        .map(|_| {
            let mut total = (0.0, 0.0);
            for _ in 0..blocks.len() {
                let b = blocks[(rng.next_u64() % blocks.len() as u64) as usize];
                total = (total.0 + b.0, total.1 + b.1);
            }
            skill(total.0, total.1)
        })
        .collect();
    draws.sort_by(f64::total_cmp);
    let at = |q: f64| draws[((reps - 1) as f64 * q).round() as usize];
    (at(0.025), at(0.975))
}
