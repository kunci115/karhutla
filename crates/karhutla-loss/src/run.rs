//! One call from the event loss table to curves with intervals.
use crate::interval::{parametric_interval, season_interval, Interval};
use crate::{
    aal, curves, simulate_parametric, simulate_resample, CurvePoint, Elt, Parametric, Ylt,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    Resample,
    Parametric,
}

#[derive(Debug, Clone)]
pub struct Settings {
    pub years: usize,
    pub seed: u64,
    pub model: Model,
    pub periods: Vec<f64>,
    /// Bootstrap replicates.
    pub reps: usize,
    /// Simulated years per replicate of the parametric bootstrap.
    pub years_b: usize,
}

pub struct Outcome {
    pub elt: Elt,
    pub ylt: Ylt,
    pub curves: Vec<CurvePoint>,
    /// Per period; `None` where the method gives no interval.
    pub intervals: Vec<Option<Interval>>,
    pub aal: f64,
    /// The mean of the table, `Σ mean × rate`: what `aal` estimates.
    pub aal_exact: f64,
    pub tau: f64,
    /// For the parametric model: whether a Pareto tail could be fitted.
    pub tail_fitted: Option<bool>,
    /// The fitted model, for the parametric method.
    pub fit: Option<Parametric>,
}

pub fn run(elt: Elt, s: &Settings) -> Outcome {
    let record = elt.seasons.len();
    let aal_exact = elt.rows.iter().map(|r| r.mean * r.rate).sum();
    let bootstrap_seed = s.seed ^ 0x5bd1_e995;
    let none = || vec![None; s.periods.len()];
    let (ylt, intervals, fit) = match s.model {
        Model::Resample => (
            simulate_resample(&elt, s.years, s.seed),
            if s.reps == 0 {
                none()
            } else {
                season_interval(&elt, &s.periods, s.reps, bootstrap_seed)
            },
            None,
        ),
        Model::Parametric => {
            let model = Parametric::fit(&elt);
            (
                simulate_parametric(&model, s.years, s.seed),
                if s.reps == 0 {
                    none()
                } else {
                    parametric_interval(&elt, &s.periods, s.reps, s.years_b, bootstrap_seed)
                        .into_iter()
                        .map(Some)
                        .collect()
                },
                Some(model),
            )
        }
    };
    let curves = curves(&ylt, &s.periods, record);
    Outcome {
        aal: aal(&ylt),
        aal_exact,
        tau: elt.tau,
        tail_fitted: fit.as_ref().map(|m| m.tail.is_some()),
        fit,
        curves,
        intervals,
        ylt,
        elt,
    }
}
