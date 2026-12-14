//! Ridge logistic regression by Newton's method. Rows are summed in fixed-size
//! chunks and the chunks added in order, so any thread count gives the same bits.
use crate::HazardError;
use rayon::prelude::*;

const CHUNK: usize = 8192;

/// Probability for one feature row.
pub fn predict(beta: &[f64], row: &[f64]) -> f64 {
    let z: f64 = beta.iter().zip(row).map(|(b, x)| b * x).sum();
    1.0 / (1.0 + libm::exp(-z))
}

/// Loss, gradient and lower-triangular Hessian of a set of rows.
struct Sums {
    loss: f64,
    gradient: Vec<f64>,
    hessian: Vec<f64>,
}

fn sums(x: &[f64], y: &[bool], k: usize, beta: &[f64]) -> Sums {
    let parts: Vec<Sums> = x
        .par_chunks(CHUNK * k)
        .zip(y.par_chunks(CHUNK))
        .map(|(rows, labels)| {
            let mut s = Sums {
                loss: 0.0,
                gradient: vec![0.0; k],
                hessian: vec![0.0; k * k],
            };
            for (row, &label) in rows.chunks_exact(k).zip(labels) {
                let z: f64 = beta.iter().zip(row).map(|(b, v)| b * v).sum();
                // log(1 + e^z) without overflow.
                let soft = z.max(0.0) + libm::log1p(libm::exp(-z.abs()));
                let p = 1.0 / (1.0 + libm::exp(-z));
                let target = f64::from(u8::from(label));
                s.loss += soft - target * z;
                let weight = p * (1.0 - p);
                for i in 0..k {
                    s.gradient[i] += (p - target) * row[i];
                    for j in 0..=i {
                        s.hessian[i * k + j] += weight * row[i] * row[j];
                    }
                }
            }
            s
        })
        .collect();
    let mut total = Sums {
        loss: 0.0,
        gradient: vec![0.0; k],
        hessian: vec![0.0; k * k],
    };
    for p in parts {
        total.loss += p.loss;
        total
            .gradient
            .iter_mut()
            .zip(&p.gradient)
            .for_each(|(a, b)| *a += b);
        total
            .hessian
            .iter_mut()
            .zip(&p.hessian)
            .for_each(|(a, b)| *a += b);
    }
    total
}

/// Add the ridge penalty on every coefficient but the first (the intercept).
fn penalise(s: &mut Sums, beta: &[f64], ridge: f64) {
    let k = beta.len();
    for i in 1..k {
        s.loss += 0.5 * ridge * beta[i] * beta[i];
        s.gradient[i] += ridge * beta[i];
        s.hessian[i * k + i] += ridge;
    }
}

/// Solve `a x = b` for symmetric positive definite `a`, given its lower half.
fn solve(a: &[f64], b: &[f64]) -> Option<Vec<f64>> {
    let k = b.len();
    let mut l = vec![0.0; k * k];
    for i in 0..k {
        for j in 0..=i {
            let dot: f64 = (0..j).map(|m| l[i * k + m] * l[j * k + m]).sum();
            let v = a[i * k + j] - dot;
            if i == j {
                if !(v > 0.0 && v.is_finite()) {
                    return None;
                }
                l[i * k + i] = v.sqrt();
            } else {
                l[i * k + j] = v / l[j * k + j];
            }
        }
    }
    let mut x = b.to_vec();
    for i in 0..k {
        let dot: f64 = (0..i).map(|m| l[i * k + m] * x[m]).sum();
        x[i] = (x[i] - dot) / l[i * k + i];
    }
    for i in (0..k).rev() {
        let dot: f64 = (i + 1..k).map(|m| l[m * k + i] * x[m]).sum();
        x[i] = (x[i] - dot) / l[i * k + i];
    }
    Some(x)
}

/// Fit `P(y) = sigmoid(beta . x)`. `x` holds `k` values per row and the first
/// is the intercept.
pub fn fit_logistic(x: &[f64], y: &[bool], k: usize, ridge: f64) -> Result<Vec<f64>, HazardError> {
    if k == 0 || x.len() != y.len() * k || y.is_empty() {
        return Err(HazardError::Fit("rows and labels do not match".into()));
    }
    let mut beta = vec![0.0; k];
    let mut now = sums(x, y, k, &beta);
    penalise(&mut now, &beta, ridge);
    for _ in 0..100 {
        let step = solve(&now.hessian, &now.gradient)
            .ok_or_else(|| HazardError::Fit("a feature is redundant or not finite".into()))?;
        // Halve the step until the loss does not rise.
        let mut scale = 1.0;
        let (next_beta, next) = loop {
            let trial: Vec<f64> = beta.iter().zip(&step).map(|(b, s)| b - scale * s).collect();
            let mut s = sums(x, y, k, &trial);
            penalise(&mut s, &trial, ridge);
            if s.loss <= now.loss || scale < 1e-6 {
                break (trial, s);
            }
            scale *= 0.5;
        };
        let moved = step.iter().fold(0.0f64, |m, s| m.max((scale * s).abs()));
        beta = next_beta;
        now = next;
        if moved < 1e-8 {
            return Ok(beta);
        }
    }
    Err(HazardError::Fit("no convergence in 100 steps".into()))
}
