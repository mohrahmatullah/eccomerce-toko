//! media-upload-pipeline 1.4 (N04, M03, M04, E03): verifikasi isi berkas.

#[path = "common/media_samples.rs"]
mod samples;

use domain::media_policy::{Issue, Kind};
use samples::*;
use services::media_verify::{mp4_duration_secs, sniff, verify};
use sha2::{Digest, Sha256};

fn sha(b: &[u8]) -> Vec<u8> {
    Sha256::digest(b).to_vec()
}

#[test]
fn sniff_recognises_real_signatures_only() {
    assert_eq!(sniff(&jpeg_with_exif(None)), Some(Kind::Jpeg));
    assert_eq!(sniff(&png_with_exif(None)), Some(Kind::Png));
    assert_eq!(sniff(&webp_with_exif(None)), Some(Kind::Webp));
    assert_eq!(sniff(&mp4(5, false)), Some(Kind::Mp4));
    assert_eq!(sniff(b"\x7fELF\x02\x01\x01\0"), None);
    assert_eq!(sniff(b""), None);
}

#[test]
fn valid_file_passes() {
    let b = jpeg_with_exif(None);
    assert_eq!(verify(Kind::Jpeg, b.len() as i64, &sha(&b), &b), Ok(()));
}

#[test]
fn n04_elf_named_jpg_is_a_mime_mismatch() {
    let b = b"\x7fELF\x02\x01\x01\0\0\0\0\0\0\0\0\0".to_vec();
    assert_eq!(
        verify(Kind::Jpeg, b.len() as i64, &sha(&b), &b),
        Err(Issue::MimeMismatch)
    );
    // png yang mengaku jpeg juga ditolak
    let p = png_with_exif(None);
    assert_eq!(
        verify(Kind::Jpeg, p.len() as i64, &sha(&p), &p),
        Err(Issue::MimeMismatch)
    );
}

#[test]
fn m03_wrong_sha256_is_a_hash_mismatch() {
    let b = jpeg_with_exif(None);
    assert_eq!(
        verify(Kind::Jpeg, b.len() as i64, &sha(b"lain"), &b),
        Err(Issue::HashMismatch)
    );
}

#[test]
fn m04_upload_bigger_than_declared_is_size_exceeded() {
    let b = jpeg_with_exif(None);
    assert_eq!(
        verify(Kind::Jpeg, 10, &sha(&b), &b),
        Err(Issue::SizeExceeded)
    );
}

#[test]
fn e03_video_duration_limit_is_30_seconds() {
    let ok = mp4(30, false);
    assert_eq!(verify(Kind::Mp4, ok.len() as i64, &sha(&ok), &ok), Ok(()));
    let long = mp4(31, false);
    assert_eq!(
        verify(Kind::Mp4, long.len() as i64, &sha(&long), &long),
        Err(Issue::DurationExceeded)
    );
}

#[test]
fn mp4_duration_handles_fragmented_files_and_rejects_unknown() {
    assert_eq!(mp4_duration_secs(&mp4(10, false)), Some(10.0));
    assert_eq!(
        mp4_duration_secs(&mp4(10, true)),
        Some(10.0),
        "durasi dari mehd"
    );
    // fragmented 31 dtk tidak lolos
    let frag = mp4(31, true);
    assert_eq!(
        verify(Kind::Mp4, frag.len() as i64, &sha(&frag), &frag),
        Err(Issue::DurationExceeded)
    );
    // tanpa moov -> durasi tak diketahui -> ditolak (fallback tolak)
    let mut broken = mp4(5, false);
    broken.truncate(30);
    assert_eq!(mp4_duration_secs(&broken), None);
    assert_eq!(
        verify(Kind::Mp4, broken.len() as i64, &sha(&broken), &broken),
        Err(Issue::DurationExceeded)
    );
}
