use karhutla_loss::{Elt, EventLoss};

fn loss(mean: f64) -> EventLoss {
    EventLoss {
        mean,
        sd: mean * 0.5,
        max: mean * 2.0,
    }
}

fn ev(id: &str, year: i32, mean: f64) -> (String, i32, EventLoss) {
    (id.into(), year, loss(mean))
}

#[test]
fn rate_is_one_over_the_number_of_seasons_including_quiet_ones() {
    // Years 2012 to 2015 are four seasons, though only two have events.
    let elt = Elt::build(
        vec![ev("a", 2012, 5.0), ev("b", 2015, 7.0)],
        2012..=2015,
        10,
    )
    .unwrap();
    assert_eq!(elt.seasons, [2012, 2013, 2014, 2015]);
    assert!(elt.rows.iter().all(|r| r.rate == 0.25));
    assert_eq!(elt.season_index(2014), 2);
    assert_eq!(elt.small.len(), 4);
}

#[test]
fn events_outside_the_year_range_are_refused() {
    let e = Elt::build(vec![ev("a", 2020, 1.0)], 2012..=2015, 10)
        .err()
        .unwrap()
        .to_string();
    assert!(e.contains("2020"), "{e}");
    assert!(Elt::build(Vec::new(), std::ops::RangeInclusive::new(2015, 2012), 10).is_err());
}

#[test]
fn tau_keeps_at_most_m_large_events_per_season_on_average() {
    let events: Vec<_> = (0..1000)
        .map(|i| ev(&format!("e{i}"), 2010 + i % 10, 1.0 + f64::from(i) * 0.37))
        .collect();
    let elt = Elt::build(events, 2010..=2019, 20).unwrap();
    assert_eq!(elt.large.len(), 200);
    assert!(elt.large.iter().all(|&i| elt.rows[i].mean >= elt.tau));
    let small: f64 = elt.small.iter().map(|s| s.0).sum();
    let all: f64 = elt.rows.iter().map(|r| r.mean).sum();
    let large: f64 = elt.large.iter().map(|&i| elt.rows[i].mean).sum();
    assert!((small + large - all).abs() < 1e-6, "{small} {large} {all}");
}

#[test]
fn zero_loss_events_stay_in_the_table_but_not_in_large_or_small() {
    let elt = Elt::build(
        vec![ev("zero", 2012, 0.0), ev("some", 2012, 3.0)],
        2012..=2013,
        10,
    )
    .unwrap();
    assert_eq!(elt.rows.len(), 2);
    assert_eq!(elt.rows[0].rate, 0.5);
    assert_eq!(elt.large, [1]);
    assert_eq!(elt.small, [(0.0, 0.0), (0.0, 0.0)]);
}

#[test]
fn small_sums_per_season_match_a_hand_count() {
    // Budget is 1 large event per season over 2 seasons: the two largest.
    let events = vec![
        ev("a", 2012, 10.0),
        ev("b", 2012, 2.0),
        ev("c", 2012, 3.0),
        ev("d", 2013, 20.0),
        ev("e", 2013, 4.0),
    ];
    let elt = Elt::build(events, 2012..=2013, 1).unwrap();
    assert_eq!(elt.large, [0, 3]);
    // Small: 2 and 3 in 2012 (sd = mean/2), 4 in 2013.
    assert_eq!(elt.small[0], (5.0, 1.0 + 2.25));
    assert_eq!(elt.small[1], (4.0, 4.0));
}

#[test]
fn tau_is_zero_when_all_events_fit() {
    let elt = Elt::build(vec![ev("a", 2012, 1.0), ev("b", 2013, 2.0)], 2012..=2013, 5).unwrap();
    assert_eq!(elt.tau, 0.0);
    assert_eq!(elt.large, [0, 1]);
    assert_eq!(elt.small, [(0.0, 0.0), (0.0, 0.0)]);
}
