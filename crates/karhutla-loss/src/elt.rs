//! The event loss table, and the split of its events into large ones, which
//! are simulated one by one, and small ones, which are condensed per season.
use crate::{EventLoss, LossError};
use std::ops::RangeInclusive;

#[derive(Debug, Clone, PartialEq)]
pub struct EltRow {
    pub id: String,
    pub year: i32,
    /// Seasons in which this event happened once, per season: `1 / seasons`.
    pub rate: f64,
    pub mean: f64,
    pub sd: f64,
    pub max: f64,
}

#[derive(Debug, Clone)]
pub struct Elt {
    pub rows: Vec<EltRow>,
    /// Every calendar year of the record, quiet ones included.
    pub seasons: Vec<i32>,
    /// Events with a mean loss of at least `tau` are large.
    pub tau: f64,
    /// Indices into `rows`, ascending.
    pub large: Vec<usize>,
    /// Per season, the sum of the means and the sum of the variances of the
    /// small events with a loss.
    pub small: Vec<(f64, f64)>,
}

impl Elt {
    /// `large_per_season` is the average number of large events a season may
    /// have; `tau` is the smallest threshold that keeps to it.
    pub fn build(
        events: Vec<(String, i32, EventLoss)>,
        years: RangeInclusive<i32>,
        large_per_season: usize,
    ) -> Result<Self, LossError> {
        let seasons: Vec<i32> = years.clone().collect();
        if seasons.is_empty() {
            return Err(LossError::Data("the range of years is empty".into()));
        }
        let rate = 1.0 / seasons.len() as f64;
        let mut rows = Vec::with_capacity(events.len());
        for (id, year, loss) in events {
            if !years.contains(&year) {
                return Err(LossError::Data(format!(
                    "event {id} is in {year}, outside the years {} to {}",
                    years.start(),
                    years.end()
                )));
            }
            rows.push(EltRow {
                id,
                year,
                rate,
                mean: loss.mean,
                sd: loss.sd,
                max: loss.max,
            });
        }

        let mut means: Vec<f64> = rows.iter().map(|r| r.mean).filter(|&m| m > 0.0).collect();
        let budget = large_per_season.saturating_mul(seasons.len());
        let tau = if means.len() <= budget {
            0.0
        } else {
            let (_, cut, _) = means.select_nth_unstable_by(budget, |a, b| b.total_cmp(a));
            // Smallest value above the first one left out.
            cut.next_up()
        };

        let first = *years.start();
        let mut large = Vec::new();
        let mut small = vec![(0.0, 0.0); seasons.len()];
        for (i, r) in rows.iter().enumerate() {
            if r.mean <= 0.0 {
                continue;
            }
            if r.mean >= tau {
                large.push(i);
            } else {
                let s = &mut small[(r.year - first) as usize];
                s.0 += r.mean;
                s.1 += r.sd * r.sd;
            }
        }
        Ok(Self {
            rows,
            seasons,
            tau,
            large,
            small,
        })
    }

    pub fn season_index(&self, year: i32) -> usize {
        (year - self.seasons[0]) as usize
    }
}
