use crate::common::{CliError, InputArgs};
use karhutla_validate::{best, read_reference, sweep};
use std::path::Path;

const RADII_M: [f64; 5] = [500.0, 750.0, 1000.0, 1500.0, 2000.0];
const GAPS_DAYS: [i64; 6] = [1, 2, 3, 5, 7, 10];

pub fn run(input: &InputArgs, reference: &Path) -> Result<(), CliError> {
    let loaded = input.load()?;
    let refs = read_reference(reference)?;
    let rows = sweep(&loaded.detections, &refs, &RADII_M, &GAPS_DAYS);
    std::fs::create_dir_all(&input.out)?;
    let mut w = csv::Writer::from_path(input.out.join("sweep.csv"))?;
    w.write_record([
        "radius_m",
        "gap_days",
        "f1",
        "precision",
        "recall",
        "split",
        "merge",
        "matched",
        "unmatched",
        "median_start_diff_days",
        "largest_event",
    ])?;
    for r in &rows {
        let s = &r.score;
        w.write_record([
            r.radius_m.to_string(),
            r.gap_days.to_string(),
            s.f1.to_string(),
            s.precision.to_string(),
            s.recall.to_string(),
            s.split.to_string(),
            s.merge.to_string(),
            s.matched.to_string(),
            s.unmatched.to_string(),
            s.median_start_diff_days.to_string(),
            r.largest_event.to_string(),
        ])?;
    }
    w.flush()?;
    match best(&rows) {
        Some(b) if b.score.f1 > 0.0 => println!(
            "best: radius {} m, gap {} days, F1 {:.3}",
            b.radius_m, b.gap_days, b.score.f1
        ),
        _ => println!("best: radius none — no detection pairs matched the reference"),
    }
    Ok(())
}
