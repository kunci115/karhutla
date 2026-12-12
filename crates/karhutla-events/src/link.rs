use karhutla_core::Detection;
use serde::{Deserialize, Serialize};

/// Decides which detections belong together.
///
/// `track` only offers pairs within `radius_m` and `max_gap_minutes`;
/// `linked` may reject such a pair.
pub trait Linker: Sync {
    fn radius_m(&self) -> f64;
    fn max_gap_minutes(&self) -> i64;
    fn linked(&self, a: &Detection, b: &Detection) -> bool;
}

/// Connected components in space and time.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpaceTimeLinker {
    pub radius_m: f64,
    pub max_gap_minutes: i64,
}

impl Default for SpaceTimeLinker {
    fn default() -> Self {
        Self {
            radius_m: 1000.0,
            max_gap_minutes: 5 * 1440,
        }
    }
}

impl Linker for SpaceTimeLinker {
    fn radius_m(&self) -> f64 {
        self.radius_m
    }
    fn max_gap_minutes(&self) -> i64 {
        self.max_gap_minutes
    }
    fn linked(&self, _: &Detection, _: &Detection) -> bool {
        true
    }
}

/// Baseline: only detections of the same UTC day link.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SameDayLinker {
    pub radius_m: f64,
}

impl Linker for SameDayLinker {
    fn radius_m(&self) -> f64 {
        self.radius_m
    }
    fn max_gap_minutes(&self) -> i64 {
        1439
    }
    fn linked(&self, a: &Detection, b: &Detection) -> bool {
        a.time.day() == b.time.day()
    }
}

/// Baseline: every detection is its own event.
#[derive(Debug, Clone, Copy, Default)]
pub struct SingletonLinker;

impl Linker for SingletonLinker {
    fn radius_m(&self) -> f64 {
        0.0
    }
    fn max_gap_minutes(&self) -> i64 {
        0
    }
    fn linked(&self, _: &Detection, _: &Detection) -> bool {
        false
    }
}
