use karhutla_core::geo::{cell_center, cell_of, Cell};
use karhutla_core::BBox;
use karhutla_validate::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use tiff::encoder::{colortype, TiffEncoder};
use tiff::tags::Tag;

fn cell(x: i32) -> Cell {
    Cell { y: 0, x }
}

#[test]
fn area_weighted_scores() {
    let footprint: BTreeSet<Cell> = [cell(1), cell(2)].into();
    let burned: BTreeMap<Cell, f64> = [(cell(1), 1.0), (cell(3), 0.5)].into();
    let s = score_spatial(&footprint, &burned, &|_| true);
    assert_eq!((s.tp_ha, s.fp_ha, s.fn_ha), (14.0625, 14.0625, 7.03125));
    assert!((s.dice - 4.0 / 7.0).abs() < 1e-12);
    assert!((s.omission - 1.0 / 3.0).abs() < 1e-12);
    assert_eq!(s.commission, 0.5);
    assert!((s.bias - 4.0 / 3.0).abs() < 1e-12);
    let none = score_spatial(&footprint, &burned, &|_| false);
    assert_eq!(
        (none.tp_ha, none.dice, none.omission, none.commission),
        (0.0, 0.0, 0.0, 0.0)
    );
}

#[test]
fn patches_are_eight_connected() {
    let burned: BTreeMap<Cell, f64> = [
        (Cell { y: 0, x: 0 }, 1.0),
        (Cell { y: 1, x: 1 }, 1.0),
        (Cell { y: 5, x: 5 }, 0.5),
    ]
    .into();
    let p = patches(&burned);
    let areas: Vec<f64> = p.iter().map(|(_, a)| *a).collect();
    assert_eq!(areas, vec![28.125, 7.03125]);
}

#[test]
fn size_classes() {
    for (ha, class) in [
        (14.0, "<100"),
        (100.0, "100-1000"),
        (999.9, "100-1000"),
        (1000.0, ">=1000"),
    ] {
        assert_eq!(size_class(ha), class);
    }
}

/// Pixels of 1/4 cell width; the left half of one cell is burned.
#[test]
fn burned_fraction_from_a_raster() {
    let target = cell_of(-2.0, 113.0);
    let (lat, lon) = cell_center(target);
    let deg = 375.0 / 6_371_007.181_f64.to_radians() / 8.0; // 1/8 cell in degrees
    let (w, h) = (32u32, 32u32);
    let origin = (lon - 16.0 * deg, lat + 16.0 * deg);
    let data: Vec<u8> = (0..h)
        .flat_map(|row| {
            (0..w).map(move |col| {
                let x = origin.0 + (f64::from(col) + 0.5) * deg;
                let y = origin.1 - (f64::from(row) + 0.5) * deg;
                u8::from(cell_of(y, x) == target && x < lon)
            })
        })
        .collect();
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("burned.tif");
    let mut enc = TiffEncoder::new(std::fs::File::create(&path).unwrap()).unwrap();
    let mut img = enc.new_image::<colortype::Gray8>(w, h).unwrap();
    let tags = img.encoder();
    tags.write_tag(Tag::ModelPixelScaleTag, &[deg, deg, 0.0][..])
        .unwrap();
    tags.write_tag(
        Tag::ModelTiepointTag,
        &[0.0f64, 0.0, 0.0, origin.0, origin.1, 0.0][..],
    )
    .unwrap();
    tags.write_tag(
        Tag::GeoKeyDirectoryTag,
        &[1u16, 1, 0, 1, 2048, 0, 1, 4326][..],
    )
    .unwrap();
    img.write_data(&data).unwrap();

    let bbox = BBox {
        west: lon - 1e-6,
        south: lat - 1e-6,
        east: lon + 1e-6,
        north: lat + 1e-6,
    };
    let f = burned_fraction(&path, bbox).unwrap();
    assert_eq!(f.len(), 1);
    assert!((f[&target] - 0.5).abs() < 0.07, "{}", f[&target]);
}
