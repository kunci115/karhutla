use crate::{Panel, Week};

/// Names of the built-in features, in order. Covariates follow them.
pub const FEATURES: [&str; 6] = [
    "intercept",
    "logit_climatology",
    "fired_prev",
    "log_count_4w",
    "neighbours_prev",
    "season_anomaly",
];

/// An extra predictor, as `[cell * weeks + (week - origin)]`. The value for
/// week `t` must be computed from data before week `t`.
#[derive(Debug)]
pub struct Covariate {
    pub name: String,
    pub origin: Week,
    pub weeks: usize,
    pub values: Vec<f32>,
}

impl Covariate {
    /// Zero outside the covered weeks. A covariate with one week is constant.
    pub fn value(&self, c: usize, week: Week) -> f64 {
        if self.weeks == 1 {
            return f64::from(self.values[c]);
        }
        let t = week.0 - self.origin.0;
        if t < 0 || t as usize >= self.weeks {
            return 0.0;
        }
        f64::from(self.values[c * self.weeks + t as usize])
    }

    /// The same value in every week, such as a peat share.
    pub fn constant(name: &str, per_cell: Vec<f32>) -> Self {
        Self {
            name: name.into(),
            origin: Week(0),
            weeks: 1,
            values: per_cell,
        }
    }
}

/// Log of how many cells burned over the four weeks before `week`, relative to
/// what the climatology expected: positive in an unusually fiery season.
pub(crate) fn season_anomaly(panel: &Panel, clim: &[f64], week: Week) -> f64 {
    let (mut observed, mut expected) = (0.0, 0.0);
    for back in 1..=4 {
        let w = Week(week.0 - back);
        if !panel.observed(w) {
            continue;
        }
        for c in 0..panel.cells().len() {
            observed += f64::from(u8::from(panel.fired(c, w)));
            expected += clim[c * 52 + w.of_year() as usize];
        }
    }
    libm::log((observed + 1.0) / (expected + 1.0))
}

/// Features of cell `c` for week `week`. `clim` is the climatology of that year.
pub fn features(
    panel: &Panel,
    clim: &[f64],
    covariates: &[Covariate],
    c: usize,
    week: Week,
) -> Vec<f64> {
    let mut row = Vec::with_capacity(FEATURES.len() + covariates.len());
    let anomaly = season_anomaly(panel, clim, week);
    fill(&mut row, panel, clim, covariates, c, week, anomaly);
    row
}

/// As [`features`], appending to `row`, with the anomaly computed once per week.
pub(crate) fn fill(
    row: &mut Vec<f64>,
    panel: &Panel,
    clim: &[f64],
    covariates: &[Covariate],
    c: usize,
    week: Week,
    anomaly: f64,
) {
    let p = clim[c * 52 + week.of_year() as usize];
    let previous = Week(week.0 - 1);
    let recent: u32 = (1..=4).map(|b| panel.count(c, Week(week.0 - b))).sum();
    let cell = panel.cells()[c];
    let mut burning = 0;
    for dy in -1..=1 {
        for dx in -1..=1 {
            if (dy, dx) == (0, 0) {
                continue;
            }
            let other = crate::Cell {
                y: cell.y + dy,
                x: cell.x + dx,
            };
            if panel
                .index_of(other)
                .is_some_and(|n| panel.fired(n, previous))
            {
                burning += 1;
            }
        }
    }
    row.extend([
        1.0,
        libm::log(p / (1.0 - p)),
        f64::from(u8::from(panel.fired(c, previous))),
        libm::log1p(f64::from(recent)),
        f64::from(burning) / 8.0,
        anomaly,
    ]);
    row.extend(covariates.iter().map(|v| v.value(c, week)));
}
