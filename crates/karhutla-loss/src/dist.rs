//! Random draws that give the same numbers on every machine: only `libm`
//! functions and one seeded generator.
use karhutla_hazard::SplitMix64;

const GOLDEN: u64 = 0x9e37_79b9_7f4a_7c15;

fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// An independent stream for each `(seed, index)`. The state goes through the
/// mixer first, so neighbouring indices are not shifted copies of each other.
pub fn stream(seed: u64, index: u64) -> SplitMix64 {
    SplitMix64(mix(
        seed.wrapping_add(GOLDEN) ^ mix(index.wrapping_add(GOLDEN))
    ))
}

/// Uniform in `(0, 1]`.
fn open_unit(rng: &mut SplitMix64) -> f64 {
    1.0 - rng.next_f64()
}

/// Standard normal by the Box-Muller transform; the second value is dropped.
pub fn normal(rng: &mut SplitMix64) -> f64 {
    let u1 = open_unit(rng);
    let u2 = rng.next_f64();
    libm::sqrt(-2.0 * libm::log(u1)) * libm::cos(2.0 * std::f64::consts::PI * u2)
}

/// Gamma with the given shape and scale 1 (Marsaglia and Tsang).
pub fn gamma(rng: &mut SplitMix64, shape: f64) -> f64 {
    if shape < 1.0 {
        let boost = libm::pow(open_unit(rng), 1.0 / shape);
        return gamma(rng, shape + 1.0) * boost;
    }
    let d = shape - 1.0 / 3.0;
    let c = 1.0 / libm::sqrt(9.0 * d);
    loop {
        let x = normal(rng);
        let t = 1.0 + c * x;
        if t <= 0.0 {
            continue;
        }
        let v = t * t * t;
        let u = open_unit(rng);
        if u < 1.0 - 0.0331 * x * x * x * x
            || libm::log(u) < 0.5 * x * x + d * (1.0 - v + libm::log(v))
        {
            return d * v;
        }
    }
}

/// Natural log of a gamma draw. For a small shape the draw itself underflows,
/// its log does not.
fn gamma_log(rng: &mut SplitMix64, shape: f64) -> f64 {
    if shape < 1.0 {
        libm::log(gamma(rng, shape + 1.0)) + libm::log(open_unit(rng)) / shape
    } else {
        libm::log(gamma(rng, shape))
    }
}

/// A value in `[0, max]` with the given mean and standard deviation, from a
/// Beta distribution. When no Beta has that deviation for this mean, the
/// largest possible one is used (nearly all or nothing, with the right mean).
/// A zero deviation, a mean of 0 or `max`, or no range give the mean itself.
pub fn beta_mean_sd(rng: &mut SplitMix64, mean: f64, sd: f64, max: f64) -> f64 {
    if !(max > 0.0 && sd > 0.0 && mean > 0.0 && mean < max) {
        return mean;
    }
    let m = mean / max;
    // No Beta has a variance of m(1-m) or more; stay just under it.
    let v = ((sd / max) * (sd / max)).min(0.99 * m * (1.0 - m));
    let common = m * (1.0 - m) / v - 1.0;
    let log_a = gamma_log(rng, m * common);
    let log_b = gamma_log(rng, (1.0 - m) * common);
    max / (1.0 + libm::exp(log_b - log_a))
}

/// Poisson: multiplication for small means, the PTRS rejection method of
/// Hormann above.
pub fn poisson(rng: &mut SplitMix64, lambda: f64) -> u64 {
    if lambda.is_nan() || lambda <= 0.0 {
        return 0;
    }
    if lambda < 30.0 {
        let limit = libm::exp(-lambda);
        let (mut p, mut k) = (1.0, 0u64);
        loop {
            p *= rng.next_f64();
            if p <= limit {
                return k;
            }
            k += 1;
        }
    }
    let slam = libm::sqrt(lambda);
    let log_lambda = libm::log(lambda);
    let b = 0.931 + 2.53 * slam;
    let a = -0.059 + 0.02483 * b;
    let inv_alpha = 1.1239 + 1.1328 / (b - 3.4);
    let vr = 0.9277 - 3.6224 / (b - 2.0);
    loop {
        let u = rng.next_f64() - 0.5;
        let v = rng.next_f64();
        let us = 0.5 - libm::fabs(u);
        let k = libm::floor((2.0 * a / us + b) * u + lambda + 0.43);
        if us >= 0.07 && v <= vr {
            return k as u64;
        }
        if k < 0.0 || (us < 0.013 && v > us) {
            continue;
        }
        if libm::log(v) + libm::log(inv_alpha) - libm::log(a / (us * us) + b)
            <= -lambda + k * log_lambda - libm::lgamma(k + 1.0)
        {
            return k as u64;
        }
    }
}

/// Negative binomial with this mean and dispersion `k` (variance
/// `mean + mean² / k`), as a Poisson whose mean is a gamma draw. An infinite
/// dispersion is a Poisson.
pub fn neg_binomial(rng: &mut SplitMix64, mean: f64, dispersion: f64) -> u64 {
    if mean.is_nan() || mean <= 0.0 {
        return 0;
    }
    if !dispersion.is_finite() || dispersion <= 0.0 {
        return poisson(rng, mean);
    }
    let lambda = gamma(rng, dispersion) * mean / dispersion;
    poisson(rng, lambda)
}

/// Quantile `u` of the Generalised Pareto distribution above its threshold.
pub fn gpd_quantile(u: f64, shape: f64, scale: f64) -> f64 {
    let tail = 1.0 - u;
    if libm::fabs(shape) < 1e-12 {
        -scale * libm::log(tail)
    } else {
        scale / shape * (libm::pow(tail, -shape) - 1.0)
    }
}

/// Draws an index with probability proportional to its weight, in constant
/// time after a linear build (Vose's alias method).
pub struct Alias {
    probability: Vec<f64>,
    alias: Vec<usize>,
}

impl Alias {
    pub fn new(weights: &[f64]) -> Self {
        let n = weights.len();
        let total: f64 = weights.iter().sum();
        let mut probability = vec![1.0; n];
        let mut alias: Vec<usize> = (0..n).collect();
        if n == 0 || total.is_nan() || total <= 0.0 {
            return Self { probability, alias };
        }
        let mut scaled: Vec<f64> = weights.iter().map(|w| w * n as f64 / total).collect();
        let (mut small, mut large): (Vec<usize>, Vec<usize>) =
            (0..n).partition(|&i| scaled[i] < 1.0);
        while let (Some(&s), Some(&l)) = (small.last(), large.last()) {
            small.pop();
            large.pop();
            probability[s] = scaled[s];
            alias[s] = l;
            scaled[l] += scaled[s] - 1.0;
            if scaled[l] < 1.0 {
                small.push(l);
            } else {
                large.push(l);
            }
        }
        Self { probability, alias }
    }

    pub fn sample(&self, rng: &mut SplitMix64) -> usize {
        let n = self.probability.len();
        if n == 0 {
            return 0;
        }
        let i = ((rng.next_f64() * n as f64) as usize).min(n - 1);
        if rng.next_f64() < self.probability[i] {
            i
        } else {
            self.alias[i]
        }
    }
}
