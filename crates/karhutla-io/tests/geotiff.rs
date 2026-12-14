use karhutla_core::{BBox, CellSampler};
use karhutla_io::{visit_window, FloatRaster, IoError, Raster};
use std::path::PathBuf;
use tiff::encoder::{colortype, TiffEncoder};
use tiff::tags::Tag;

/// 4×3 pixels of 0.5°, upper-left corner at (110 E, 0 N).
fn write<C: colortype::ColorType>(name: &str, epsg: u16, data: &[C::Inner]) -> PathBuf
where
    [C::Inner]: tiff::encoder::TiffValue,
{
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let mut enc = TiffEncoder::new(std::fs::File::create(&path).unwrap()).unwrap();
    let mut img = enc.new_image::<C>(4, 3).unwrap();
    let tags = img.encoder();
    tags.write_tag(Tag::ModelPixelScaleTag, &[0.5f64, 0.5, 0.0][..])
        .unwrap();
    tags.write_tag(
        Tag::ModelTiepointTag,
        &[0.0f64, 0.0, 0.0, 110.0, 0.0, 0.0][..],
    )
    .unwrap();
    tags.write_tag(
        Tag::GeoKeyDirectoryTag,
        &[1u16, 1, 0, 1, 2048, 0, 1, epsg][..],
    )
    .unwrap();
    img.write_data(data).unwrap();
    path
}

/// As `write`, then tagged with GDAL's "no data" value.
fn write_nodata<C: colortype::ColorType>(name: &str, data: &[C::Inner], nodata: &str) -> PathBuf
where
    [C::Inner]: tiff::encoder::TiffValue,
{
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let mut enc = TiffEncoder::new(std::fs::File::create(&path).unwrap()).unwrap();
    let mut img = enc.new_image::<C>(4, 3).unwrap();
    let tags = img.encoder();
    tags.write_tag(Tag::ModelPixelScaleTag, &[0.5f64, 0.5, 0.0][..])
        .unwrap();
    tags.write_tag(
        Tag::ModelTiepointTag,
        &[0.0f64, 0.0, 0.0, 110.0, 0.0, 0.0][..],
    )
    .unwrap();
    tags.write_tag(
        Tag::GeoKeyDirectoryTag,
        &[1u16, 1, 0, 1, 2048, 0, 1, 4326][..],
    )
    .unwrap();
    tags.write_tag(Tag::GdalNodata, nodata).unwrap();
    img.write_data(data).unwrap();
    path
}

fn gray(name: &str) -> PathBuf {
    let data: Vec<u8> = (0..12).collect();
    write::<colortype::Gray8>(name, 4326, &data)
}

const WINDOW: BBox = BBox {
    west: 110.5,
    south: -1.0,
    east: 111.5,
    north: 0.0,
};

#[test]
fn visits_only_window_pixels() {
    let mut seen = Vec::new();
    visit_window(&gray("window.tif"), WINDOW, &mut |lat, lon, v| {
        seen.push((lat, lon, v))
    })
    .unwrap();
    assert_eq!(
        seen,
        vec![
            (-0.25, 110.75, 1),
            (-0.25, 111.25, 2),
            (-0.75, 110.75, 5),
            (-0.75, 111.25, 6)
        ]
    );
}

#[test]
fn raster_samples_the_window() {
    let r = Raster::read_window(&gray("sample.tif"), WINDOW).unwrap();
    assert_eq!(r.sample(-0.1, 110.6), Some(1));
    assert_eq!(r.sample(-0.9, 111.4), Some(6));
    assert_eq!(r.sample(0.0, 110.5), Some(1), "window edge");
    assert_eq!(r.sample(1.0, 110.6), None, "outside the image");
    let narrow = BBox {
        west: 110.5,
        south: -0.5,
        east: 111.0,
        north: 0.0,
    };
    let r = Raster::read_window(&gray("narrow.tif"), narrow).unwrap();
    assert_eq!(
        r.sample(-1.4, 110.6),
        None,
        "beyond the window and its margin"
    );
}

#[test]
fn window_outside_the_image_is_empty() {
    let far = BBox {
        west: 0.0,
        south: 0.0,
        east: 1.0,
        north: 1.0,
    };
    let mut n = 0;
    visit_window(&gray("far.tif"), far, &mut |_, _, _| n += 1).unwrap();
    assert_eq!(n, 0);
    assert_eq!(
        Raster::read_window(&gray("far2.tif"), far)
            .unwrap()
            .sample(0.5, 0.5),
        None
    );
}

#[test]
fn rejects_other_crs_and_types() {
    let data: Vec<u8> = vec![0; 12];
    let utm = write::<colortype::Gray8>("utm.tif", 32_750, &data);
    let wide = write::<colortype::Gray16>("u16.tif", 4326, &[0u16; 12]);
    for path in [utm, wide] {
        let e = visit_window(&path, WINDOW, &mut |_, _, _| {}).unwrap_err();
        assert!(matches!(e, IoError::Raster { .. }), "{e}");
    }
}

#[test]
fn palette_rasters_say_how_to_convert() {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("palette.tif");
    let mut enc = TiffEncoder::new(std::fs::File::create(&path).unwrap()).unwrap();
    let mut img = enc.new_image::<colortype::Gray8>(1, 1).unwrap();
    img.encoder()
        .write_tag(Tag::PhotometricInterpretation, 3u16)
        .unwrap();
    img.write_data(&[10u8]).unwrap();
    let e = visit_window(&path, WINDOW, &mut |_, _, _| {})
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("colour palette") && e.contains("gdal_translate"),
        "{e}"
    );
}

#[test]
fn float_raster_samples_values_and_skips_nodata() {
    let mut data: Vec<f32> = (0..12).map(|v| v as f32 * 1.5).collect();
    data[6] = -9999.0;
    data[1] = f32::NAN;
    let path = write::<colortype::Gray32Float>("rain.tif", 4326, &data);
    let r = FloatRaster::read_window(&path, WINDOW).unwrap();
    assert_eq!(r.sample(-0.25, 111.25), Some(3.0));
    assert_eq!(r.sample(-0.75, 110.75), Some(7.5));
    assert_eq!(r.sample(-0.75, 111.25), None, "negative means no data");
    assert_eq!(r.sample(-0.25, 110.75), None, "not a number");
    assert_eq!(r.sample(5.0, 110.75), None, "outside");
    assert!(FloatRaster::read_window(&gray("bytes.tif"), WINDOW).is_err());
}

#[test]
fn float_raster_honours_the_nodata_tag() {
    let mut data = vec![2.0f32; 12];
    data[1] = f32::MAX;
    let path = write_nodata::<colortype::Gray32Float>("max.tif", &data, "3.4028234663852886e+38");
    let r = FloatRaster::read_window(&path, WINDOW).unwrap();
    assert_eq!(r.sample(-0.25, 110.75), None);
}

#[test]
fn float_raster_can_read_signed_quantities() {
    let mut data = vec![-4.0f32; 12];
    data[2] = f32::NAN;
    let path = write::<colortype::Gray32Float>("wind.tif", 4326, &data);
    let r = FloatRaster::read_window(&path, WINDOW).unwrap();
    assert_eq!(r.signed(-0.25, 110.75), Some(-4.0));
    assert_eq!(r.sample(-0.25, 110.75), None, "amounts are not negative");
    assert_eq!(r.signed(-0.25, 111.25), None, "not a number");
    assert_eq!(r.signed(5.0, 110.75), None, "outside");
}
