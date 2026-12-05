//! media-upload-pipeline 1.6 (C04, E04): pembersihan EXIF dan pembacaan koordinat bukti.

#[path = "common/media_samples.rs"]
mod samples;

use domain::media_policy::Kind;
use samples::*;
use services::media_exif::{gps, strip};

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

#[test]
fn gps_is_read_from_jpeg_png_and_webp() {
    let tiff = tiff_with_gps(-6.2, 106.8, None);
    for (kind, file) in [
        (Kind::Jpeg, jpeg_with_exif(Some(&tiff))),
        (Kind::Png, png_with_exif(Some(&tiff))),
        (Kind::Webp, webp_with_exif(Some(&tiff))),
    ] {
        let (lat, lon) = gps(kind, &file).unwrap_or_else(|| panic!("{kind:?} tanpa GPS"));
        assert!(
            (lat + 6.2).abs() < 0.001 && (lon - 106.8).abs() < 0.001,
            "{kind:?}: {lat},{lon}"
        );
    }
    assert_eq!(gps(Kind::Jpeg, &jpeg_with_exif(None)), None);
}

#[test]
fn c04_strip_removes_exif_xmp_and_text_chunks() {
    let tiff = tiff_with_gps(-6.2, 106.8, None);
    let j = strip(Kind::Jpeg, &jpeg_with_exif(Some(&tiff))).unwrap();
    assert!(!contains(&j, b"Exif") && !contains(&j, b"adobe") && gps(Kind::Jpeg, &j).is_none());
    assert_eq!(&j[..2], &[0xFF, 0xD8]);
    assert!(j.ends_with(&[0xFF, 0xD9]), "isi gambar utuh");
    assert!(
        contains(&j, &[0x12, 0x34, 0xFF, 0x00, 0x56]),
        "data entropi tidak berubah"
    );

    let p = strip(Kind::Png, &png_with_exif(Some(&tiff))).unwrap();
    assert!(
        !contains(&p, b"eXIf")
            && !contains(&p, b"tEXt")
            && contains(&p, b"IDAT")
            && contains(&p, b"IEND")
    );

    let w = strip(Kind::Webp, &webp_with_exif(Some(&tiff))).unwrap();
    assert!(!contains(&w, b"EXIF") && contains(&w, b"VP8 "));
    let riff_len = u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize;
    assert_eq!(riff_len, w.len() - 8, "ukuran RIFF diperbaiki");
    assert_eq!(w[20] & 0x08, 0, "bendera EXIF di VP8X dibersihkan");
}

#[test]
fn strip_keeps_only_orientation_so_photos_do_not_turn_sideways() {
    let tiff = tiff_with_gps(-6.2, 106.8, Some(6));
    let j = strip(Kind::Jpeg, &jpeg_with_exif(Some(&tiff))).unwrap();
    assert!(gps(Kind::Jpeg, &j).is_none(), "GPS hilang");
    assert!(
        contains(&j, b"Exif"),
        "EXIF minimal berisi orientasi dipertahankan"
    );
    assert!(
        contains(
            &j,
            &[0x12, 0x01, 0x03, 0x00, 0x01, 0x00, 0x00, 0x00, 0x06, 0x00]
        ),
        "tag Orientation=6"
    );
    // orientasi 1 (normal) tidak perlu tag sama sekali
    let normal = strip(
        Kind::Jpeg,
        &jpeg_with_exif(Some(&tiff_with_gps(1.0, 2.0, Some(1)))),
    )
    .unwrap();
    assert!(!contains(&normal, b"Exif"));
}

#[test]
fn strip_of_a_clean_file_is_a_no_op_and_garbage_is_an_error() {
    let clean = jpeg_with_exif(None);
    assert_eq!(strip(Kind::Jpeg, &clean).unwrap(), clean);
    assert!(strip(Kind::Jpeg, b"bukan jpeg").is_err());
    assert!(strip(Kind::Png, b"bukan png").is_err());
    assert!(strip(Kind::Webp, b"bukan webp").is_err());
    // video tidak diubah
    let v = mp4(5, false);
    assert_eq!(strip(Kind::Mp4, &v).unwrap(), v);
}

#[test]
fn e04_handover_gps_is_extractable_before_stripping() {
    let f = jpeg_with_exif(Some(&tiff_with_gps(-6.2088, 106.8456, None)));
    let coords = gps(Kind::Jpeg, &f).unwrap();
    let clean = strip(Kind::Jpeg, &f).unwrap();
    assert!(gps(Kind::Jpeg, &clean).is_none());
    assert!((coords.0 + 6.2088).abs() < 0.001 && (coords.1 - 106.8456).abs() < 0.001);
}
