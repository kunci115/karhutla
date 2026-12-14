//! What is known on the evening of day `d` about each candidate cell.
use crate::fires::{year_of, MEMORY_DAYS};
use crate::{Candidate, Fires, SpreadError};
use karhutla_core::UtcMinutes;
use std::collections::HashMap;

/// Names of the features, in order. Each model level uses a prefix of them.
pub const FEATURES: [&str; 11] = [
    "intercept",
    "log_distance",
    "log_sources",
    "log_frp",
    "log_activity",
    "history_cell",
    "history_around",
    "peat",
    "wind_speed",
    "downwind",
    "wind_along",
];
/// Fine cells to a side of an activity block (0.1 degree).
const BLOCK: i32 = 10;

/// What the model needs to know about places.
pub trait Environment: Sync {
    /// Peat share of the place, from 0 to 1.
    fn peat(&self, lat: f64, lon: f64) -> f64;
    /// Wind of local day `day` as metres per second toward the east and north.
    fn wind(&self, day: i64, lat: f64, lon: f64) -> Option<(f64, f64)>;
}

/// One candidate of one day with its features and what happened next.
pub struct Row {
    pub candidate: Candidate,
    pub x: [f64; FEATURES.len()],
    pub burned: bool,
}

impl Fires {
    /// Burning cell-days of the last five days around each 0.1 degree block.
    fn activity(&self, d: i64) -> HashMap<(i32, i32), u32> {
        let mut blocks: HashMap<(i32, i32), u32> = HashMap::new();
        for day in d - MEMORY_DAYS + 1..=d {
            for (y, x) in self.cells_on(day) {
                let (by, bx) = (y.div_euclid(BLOCK), x.div_euclid(BLOCK));
                for dy in -2..=2 {
                    for dx in -2..=2 {
                        *blocks.entry((by + dy, bx + dx)).or_default() += 1;
                    }
                }
            }
        }
        blocks
    }

    /// Features and outcomes of the candidates of day `d`.
    pub fn rows(&self, d: i64, env: &dyn Environment) -> Result<Vec<Row>, SpreadError> {
        let activity = self.activity(d);
        let year = year_of(d);
        let next: std::collections::HashSet<(i32, i32)> = self.cells_on(d + 1).collect();
        self.candidates(d)
            .into_iter()
            .map(|c| {
                let (lat, lon) = c.centre();
                let (u, v) = env.wind(d, lat, lon).ok_or_else(|| {
                    let date = UtcMinutes(d * 1440).to_iso();
                    SpreadError::Data(format!("no wind for {} at {lat:.2},{lon:.2}", &date[..10]))
                })?;
                let speed = (u * u + v * v).sqrt();
                let (east, north) = c.direction;
                let length = (east * east + north * north).sqrt();
                let downwind = if speed > 0.0 && length > 1e-9 {
                    (u * east + v * north) / (speed * length)
                } else {
                    0.0
                };
                let around: f64 = (-1..=1)
                    .flat_map(|dy| (-1..=1).map(move |dx| (dy, dx)))
                    .map(|(dy, dx)| self.past_rate((c.y + dy, c.x + dx), year))
                    .sum();
                let lately = activity
                    .get(&(c.y.div_euclid(BLOCK), c.x.div_euclid(BLOCK)))
                    .copied()
                    .unwrap_or(0);
                let x = [
                    1.0,
                    libm::log(c.distance_km),
                    libm::log1p(f64::from(c.sources)),
                    libm::log1p(c.frp_mw.max(0.0)),
                    libm::log1p(f64::from(lately)),
                    libm::log1p(self.past_rate((c.y, c.x), year)),
                    libm::log1p(around),
                    env.peat(lat, lon),
                    speed,
                    downwind,
                    speed * downwind,
                ];
                Ok(Row {
                    burned: next.contains(&(c.y, c.x)),
                    candidate: c,
                    x,
                })
            })
            .collect()
    }
}
