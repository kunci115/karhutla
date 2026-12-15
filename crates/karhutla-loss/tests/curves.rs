use karhutla_loss::{aal, curves, YearRow, Ylt};

fn table(values: &[f64]) -> Ylt {
    Ylt {
        years: values
            .iter()
            .map(|&v| YearRow {
                n_large: 1,
                max_event: v / 2.0,
                total: v,
            })
            .collect(),
    }
}

#[test]
fn curve_of_a_known_list_matches_hand_interpolation() {
    let ylt = table(&[3.0, 1.0, 9.0, 5.0, 7.0, 2.0, 8.0, 4.0, 6.0]);
    let points = curves(&ylt, &[1.0, 2.0, 3.0, 10.0], 9);
    // Descending 9..1; the value at period R sits at rank (Y + 1) / R = 10 / R.
    let at = |i: usize| points[i].aep;
    assert_eq!(at(0), 1.0, "R = 1: the smallest");
    assert_eq!(at(1), 5.0, "R = 2: rank 5");
    assert!(
        (at(2) - (7.0 - 1.0 / 3.0)).abs() < 1e-12,
        "R = 3: rank 3.33"
    );
    assert_eq!(at(3), 9.0, "R = 10: rank 1");
    // The occurrence curve is built the same way from the largest event.
    assert_eq!(points[1].oep, 2.5);
}

#[test]
fn beyond_record_is_true_exactly_when_period_exceeds_the_record() {
    let ylt = table(&[1.0, 2.0, 3.0]);
    let points = curves(&ylt, &[2.0, 14.0, 14.5, 200.0], 14);
    let flags: Vec<bool> = points.iter().map(|p| p.beyond_record).collect();
    assert_eq!(flags, [false, false, true, true]);
    assert_eq!(
        points.iter().map(|p| p.period).collect::<Vec<_>>(),
        [2.0, 14.0, 14.5, 200.0]
    );
}

#[test]
fn periods_larger_than_the_number_of_years_clamp_to_the_largest_value() {
    let ylt = table(&[1.0, 2.0, 3.0]);
    let points = curves(&ylt, &[1000.0, 4.0], 3);
    assert_eq!(points[0].aep, 3.0);
    assert_eq!(points[0].oep, 1.5);
    assert!(points[0].beyond_record);
    // A single year: every period gives that year.
    let one = curves(&table(&[7.0]), &[1.0, 50.0], 1);
    assert!(one.iter().all(|p| p.aep == 7.0));
}

#[test]
fn empty_table_gives_zero_curves_and_zero_aal() {
    let ylt = Ylt { years: Vec::new() };
    let points = curves(&ylt, &[2.0, 100.0], 14);
    assert!(points.iter().all(|p| p.oep == 0.0 && p.aep == 0.0));
    assert_eq!(points.len(), 2);
    assert_eq!(aal(&ylt), 0.0);
}

#[test]
fn aal_is_the_mean_total() {
    let values: Vec<f64> = (1..=5000).map(f64::from).collect();
    let mean = aal(&table(&values));
    assert!((mean - 2500.5).abs() < 1e-9, "{mean}");
}

#[test]
fn oep_never_exceeds_aep() {
    let ylt = table(
        &(0..500)
            .map(|i| f64::from((i * 37) % 101))
            .collect::<Vec<_>>(),
    );
    for p in curves(&ylt, &[1.5, 2.0, 5.0, 20.0, 100.0, 500.0], 14) {
        assert!(p.oep <= p.aep, "{p:?}");
    }
}
