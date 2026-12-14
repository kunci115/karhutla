use crate::{Panel, Week};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ClimConfig {
    /// Weeks on each side of the target week that are pooled.
    pub half_window: i32,
    /// Weight of the prior, in weeks of data.
    pub strength: f64,
}

/// Probability of fire per cell and week of year, from years before `year`,
/// as `[cell * 52 + week_of_year]`.
///
/// Each value is the cell's frequency in the pooled weeks, shrunk toward the
/// cell's all-year rate scaled by the domain-wide seasonal cycle.
pub fn climatology(panel: &Panel, cfg: ClimConfig, year: i32) -> Vec<f64> {
    let n_cells = panel.cells().len();
    // Fired weeks and observed weeks for each cell and week of year.
    let mut fired = vec![0u32; n_cells * 52];
    let mut seen = [0u32; 52];
    for y in panel.first_year()..year {
        for w in 0..52 {
            let week = Week::new(y, w);
            if week < panel.start() || week > panel.end() {
                continue;
            }
            seen[w as usize] += 1;
            for c in 0..n_cells {
                fired[c * 52 + w as usize] += u32::from(panel.fired(c, week));
            }
        }
    }
    let pooled = |values: &dyn Fn(i32) -> f64, w: i32| {
        (-cfg.half_window..=cfg.half_window)
            .map(|d| values((w + d).rem_euclid(52)))
            .sum::<f64>()
    };
    let total_seen: f64 = seen.iter().map(|&v| f64::from(v)).sum();
    let by_week: Vec<f64> = (0..52)
        .map(|w| {
            (0..n_cells)
                .map(|c| f64::from(fired[c * 52 + w]))
                .sum::<f64>()
        })
        .collect();
    let overall = by_week.iter().sum::<f64>() / (total_seen * n_cells as f64).max(1.0);
    let season: Vec<f64> = (0..52)
        .map(|w| {
            let k = pooled(&|v| by_week[v as usize], w);
            let n = pooled(&|v| f64::from(seen[v as usize]), w) * n_cells as f64;
            if n > 0.0 && overall > 0.0 {
                k / n / overall
            } else {
                1.0
            }
        })
        .collect();
    let mut out = vec![0.0; n_cells * 52];
    for c in 0..n_cells {
        let own = &fired[c * 52..(c + 1) * 52];
        let rate = own.iter().map(|&v| f64::from(v)).sum::<f64>() / total_seen.max(1.0);
        for w in 0..52 {
            let k = pooled(&|v| f64::from(own[v as usize]), w);
            let n = pooled(&|v| f64::from(seen[v as usize]), w);
            let prior = (rate * season[w as usize]).min(1.0);
            let denominator = n + cfg.strength;
            let p = if denominator > 0.0 {
                (k + cfg.strength * prior) / denominator
            } else {
                prior
            };
            out[c * 52 + w as usize] = p.clamp(1e-5, 1.0 - 1e-5);
        }
    }
    out
}
