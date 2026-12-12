//! Cubic bucketing of Earth-centred positions for fixed-radius neighbour search.

pub(crate) type Key = (i64, i64, i64);

pub(crate) fn key(p: [f64; 3], side: f64) -> Key {
    let f = |v: f64| (v / side).floor() as i64;
    (f(p[0]), f(p[1]), f(p[2]))
}

/// The bucket itself and its 26 neighbours, in a fixed order.
pub(crate) fn around(k: Key) -> impl Iterator<Item = Key> {
    (-1..=1).flat_map(move |x| {
        (-1..=1).flat_map(move |y| (-1..=1).map(move |z| (k.0 + x, k.1 + y, k.2 + z)))
    })
}
