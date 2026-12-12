//! Verifikasi isi berkas unggahan (SEC-36): magic bytes, ukuran, sha256, durasi video. Murni (byte in, hasil out).

use domain::media_policy::{Issue, Kind, MAX_VIDEO_SECS};
use sha2::{Digest, Sha256};

/// Jenis berkas dari tanda tangan isi (bukan dari ekstensi atau mime yang diklaim).
pub fn sniff(b: &[u8]) -> Option<Kind> {
    if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(Kind::Jpeg)
    } else if b.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some(Kind::Png)
    } else if b.len() >= 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some(Kind::Webp)
    } else if b.len() >= 12 && &b[4..8] == b"ftyp" {
        Some(Kind::Mp4)
    } else {
        None
    }
}

fn be32(b: &[u8]) -> u64 {
    u64::from(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

fn be64(b: &[u8]) -> u64 {
    u64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
}

/// Anak atom berurutan dalam `data`: (jenis, isi).
fn atoms(data: &[u8]) -> Vec<([u8; 4], &[u8])> {
    let mut out = vec![];
    let mut i = 0;
    while i + 8 <= data.len() {
        let size = be32(&data[i..]) as usize;
        let kind = [data[i + 4], data[i + 5], data[i + 6], data[i + 7]];
        let (head, total) = match size {
            1 if i + 16 <= data.len() => (16, be64(&data[i + 8..]) as usize),
            0 => (8, data.len() - i),
            n => (8, n),
        };
        if total < head || i + total > data.len() {
            break;
        }
        out.push((kind, &data[i + head..i + total]));
        i += total;
    }
    out
}

/// Durasi (detik) dari `moov/mvhd`; untuk mp4 fragmented (durasi mvhd 0) dari `mvex/mehd`.
/// `None` bila tidak dapat ditentukan: pemanggil menolak berkas (fallback aman).
pub fn mp4_duration_secs(b: &[u8]) -> Option<f64> {
    let top = atoms(b);
    let moov = top.iter().find(|(k, _)| k == b"moov")?.1;
    let inner = atoms(moov);
    let mvhd = inner.iter().find(|(k, _)| k == b"mvhd")?.1;
    let (timescale, duration) = match *mvhd.first()? {
        0 if mvhd.len() >= 20 => (be32(&mvhd[12..]), be32(&mvhd[16..])),
        1 if mvhd.len() >= 32 => (be32(&mvhd[20..]), be64(&mvhd[24..])),
        _ => return None,
    };
    if timescale == 0 {
        return None;
    }
    let duration = if duration == 0 {
        let mvex = inner.iter().find(|(k, _)| k == b"mvex")?.1;
        let mehd = atoms(mvex).into_iter().find(|(k, _)| k == b"mehd")?.1;
        match *mehd.first()? {
            0 if mehd.len() >= 8 => be32(&mehd[4..]),
            1 if mehd.len() >= 12 => be64(&mehd[4..]),
            _ => return None,
        }
    } else {
        duration
    };
    if duration == 0 {
        return None;
    }
    Some(duration as f64 / timescale as f64)
}

/// Urutan pemeriksaan: ukuran aktual > deklarasi, magic bytes vs mime, sha256, durasi video.
pub fn verify(
    declared: Kind,
    declared_size: i64,
    declared_sha: &[u8],
    bytes: &[u8],
) -> Result<(), Issue> {
    let actual = bytes.len() as i64;
    if actual > declared_size || actual > declared.max_bytes() {
        return Err(Issue::SizeExceeded);
    }
    if sniff(bytes) != Some(declared) {
        return Err(Issue::MimeMismatch);
    }
    if Sha256::digest(bytes).as_slice() != declared_sha {
        return Err(Issue::HashMismatch);
    }
    if declared.is_video() {
        match mp4_duration_secs(bytes) {
            Some(d) if d <= f64::from(MAX_VIDEO_SECS) => {}
            _ => return Err(Issue::DurationExceeded),
        }
    }
    Ok(())
}
