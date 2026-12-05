//! Pembersihan metadata gambar tanpa mengubah piksel: EXIF/XMP/teks dibuang dari JPEG, PNG, dan WebP.
//! Orientasi dipertahankan lewat EXIF minimal (hanya tag Orientation) supaya foto tidak berputar.
//! Koordinat GPS dibaca terpisah (`gps`) untuk bukti serah-terima sebelum berkas dibersihkan.

use domain::media_policy::Kind;

#[derive(Debug, PartialEq, Eq)]
pub struct BadImage;

/// (jenis, seluruh chunk) dari PNG/WebP.
type Chunk<'a> = (&'a [u8], &'a [u8]);

fn u16_at(b: &[u8], i: usize, le: bool) -> Option<u16> {
    let s = b.get(i..i + 2)?;
    Some(if le {
        u16::from_le_bytes([s[0], s[1]])
    } else {
        u16::from_be_bytes([s[0], s[1]])
    })
}

fn u32_at(b: &[u8], i: usize, le: bool) -> Option<u32> {
    let s = b.get(i..i + 4)?;
    Some(if le {
        u32::from_le_bytes([s[0], s[1], s[2], s[3]])
    } else {
        u32::from_be_bytes([s[0], s[1], s[2], s[3]])
    })
}

/// Entri IFD: (tag, tipe, jumlah, offset bidang nilai 4 byte).
fn ifd_entries(t: &[u8], off: usize, le: bool) -> Vec<(u16, u16, u32, usize)> {
    let Some(n) = u16_at(t, off, le) else {
        return vec![];
    };
    (0..n as usize)
        .filter_map(|i| {
            let e = off + 2 + i * 12;
            Some((
                u16_at(t, e, le)?,
                u16_at(t, e + 2, le)?,
                u32_at(t, e + 4, le)?,
                e + 8,
            ))
        })
        .collect()
}

fn rational3(t: &[u8], field: usize, le: bool) -> Option<f64> {
    let off = u32_at(t, field, le)? as usize;
    let mut total = 0.0;
    for (i, div) in [1.0, 60.0, 3600.0].into_iter().enumerate() {
        let num = f64::from(u32_at(t, off + i * 8, le)?);
        let den = f64::from(u32_at(t, off + i * 8 + 4, le)?);
        if den == 0.0 {
            return None;
        }
        total += num / den / div;
    }
    Some(total)
}

fn tiff_header(t: &[u8]) -> Option<(bool, usize)> {
    let t = if t.starts_with(b"Exif\0\0") {
        &t[6..]
    } else {
        t
    };
    let le = match t.get(..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    (u16_at(t, 2, le)? == 42).then(|| (le, u32_at(t, 4, le).unwrap_or(0) as usize))
}

fn strip_exif_prefix(t: &[u8]) -> &[u8] {
    t.strip_prefix(b"Exif\0\0").unwrap_or(t)
}

pub fn tiff_orientation(t: &[u8]) -> Option<u16> {
    let t = strip_exif_prefix(t);
    let (le, ifd0) = tiff_header(t)?;
    ifd_entries(t, ifd0, le)
        .into_iter()
        .find(|e| e.0 == 0x0112)
        .and_then(|e| u16_at(t, e.3, le))
}

pub fn tiff_gps(t: &[u8]) -> Option<(f64, f64)> {
    let t = strip_exif_prefix(t);
    let (le, ifd0) = tiff_header(t)?;
    let gps_off = ifd_entries(t, ifd0, le)
        .into_iter()
        .find(|e| e.0 == 0x8825)
        .and_then(|e| u32_at(t, e.3, le))? as usize;
    let g = ifd_entries(t, gps_off, le);
    let find = |tag: u16| g.iter().find(|e| e.0 == tag).copied();
    let ref_char = |tag: u16| find(tag).and_then(|e| t.get(e.3).copied());
    let lat = rational3(t, find(2)?.3, le)?;
    let lon = rational3(t, find(4)?.3, le)?;
    let lat = if ref_char(1)? == b'S' { -lat } else { lat };
    let lon = if ref_char(3)? == b'W' { -lon } else { lon };
    Some((lat, lon))
}

/// TIFF little-endian minimal yang hanya memuat Orientation.
fn orientation_only_tiff(o: u16) -> Vec<u8> {
    let mut t = vec![b'I', b'I', 42, 0, 8, 0, 0, 0, 1, 0];
    t.extend([0x12, 0x01, 3, 0, 1, 0, 0, 0]);
    t.extend(o.to_le_bytes());
    t.extend([0, 0, 0, 0, 0, 0]);
    t
}

// ---------- JPEG ----------

fn jpeg_segments(b: &[u8]) -> Result<Vec<(u8, usize, usize)>, BadImage> {
    if !b.starts_with(&[0xFF, 0xD8]) {
        return Err(BadImage);
    }
    let mut out = vec![];
    let mut i = 2;
    while i + 4 <= b.len() {
        if b[i] != 0xFF {
            return Err(BadImage);
        }
        let marker = b[i + 1];
        if marker == 0xDA {
            out.push((marker, i, b.len())); // SOS: sisanya data entropi sampai EOI
            return Ok(out);
        }
        let len = usize::from(u16_at(b, i + 2, false).ok_or(BadImage)?);
        if len < 2 || i + 2 + len > b.len() {
            return Err(BadImage);
        }
        out.push((marker, i, i + 2 + len));
        i += 2 + len;
    }
    Err(BadImage)
}

fn jpeg_exif(b: &[u8]) -> Option<&[u8]> {
    jpeg_segments(b).ok()?.into_iter().find_map(|(m, s, e)| {
        (m == 0xE1 && b[s + 4..e].starts_with(b"Exif\0\0")).then(|| &b[s + 4..e])
    })
}

fn strip_jpeg(b: &[u8]) -> Result<Vec<u8>, BadImage> {
    let segs = jpeg_segments(b)?;
    let orientation = jpeg_exif(b)
        .and_then(tiff_orientation)
        .filter(|o| *o != 1 && (2..=8).contains(o));
    let mut out = vec![0xFF, 0xD8];
    let mut wrote_orientation = false;
    for (marker, s, e) in segs {
        // APP1 (EXIF/XMP), APP13 (IPTC/Photoshop), COM: metadata; dibuang.
        if matches!(marker, 0xE1 | 0xED | 0xFE) {
            continue;
        }
        if let Some(o) = orientation.filter(|_| !wrote_orientation && marker != 0xE0) {
            let mut p = b"Exif\0\0".to_vec();
            p.extend(orientation_only_tiff(o));
            out.extend([0xFF, 0xE1]);
            out.extend(((p.len() + 2) as u16).to_be_bytes());
            out.extend(p);
            wrote_orientation = true;
        }
        out.extend(&b[s..e]);
    }
    Ok(out)
}

// ---------- PNG ----------

fn png_chunks(b: &[u8]) -> Result<Vec<Chunk<'_>>, BadImage> {
    if !b.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Err(BadImage);
    }
    let mut out = vec![];
    let mut i = 8;
    while i + 12 <= b.len() {
        let len = u32_at(b, i, false).ok_or(BadImage)? as usize;
        if i + 12 + len > b.len() {
            return Err(BadImage);
        }
        out.push((&b[i + 4..i + 8], &b[i..i + 12 + len]));
        i += 12 + len;
    }
    Ok(out)
}

fn strip_png(b: &[u8]) -> Result<Vec<u8>, BadImage> {
    let mut out = b[..8.min(b.len())].to_vec();
    for (kind, whole) in png_chunks(b)? {
        if matches!(kind, b"eXIf" | b"tEXt" | b"iTXt" | b"zTXt" | b"tIME") {
            continue;
        }
        out.extend(whole);
    }
    Ok(out)
}

fn png_exif(b: &[u8]) -> Option<&[u8]> {
    png_chunks(b)
        .ok()?
        .into_iter()
        .find(|(k, _)| *k == b"eXIf")
        .map(|(_, w)| &w[8..w.len() - 4])
}

// ---------- WebP ----------

fn webp_chunks(b: &[u8]) -> Result<Vec<Chunk<'_>>, BadImage> {
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WEBP" {
        return Err(BadImage);
    }
    let mut out = vec![];
    let mut i = 12;
    while i + 8 <= b.len() {
        let len = u32_at(b, i + 4, true).ok_or(BadImage)? as usize;
        let total = 8 + len + (len % 2);
        if i + 8 + len > b.len() {
            return Err(BadImage);
        }
        out.push((&b[i..i + 4], &b[i..(i + total).min(b.len())]));
        i += total;
    }
    Ok(out)
}

fn strip_webp(b: &[u8]) -> Result<Vec<u8>, BadImage> {
    let mut body = b"WEBP".to_vec();
    for (kind, whole) in webp_chunks(b)? {
        match kind {
            b"EXIF" | b"XMP " => {}
            b"VP8X" => {
                let mut c = whole.to_vec();
                if c.len() > 8 {
                    c[8] &= !(0x08 | 0x04); // bendera EXIF dan XMP
                }
                body.extend(c);
            }
            _ => body.extend(whole),
        }
    }
    let mut out = b"RIFF".to_vec();
    out.extend((body.len() as u32).to_le_bytes());
    out.extend(body);
    Ok(out)
}

fn webp_exif(b: &[u8]) -> Option<&[u8]> {
    webp_chunks(b)
        .ok()?
        .into_iter()
        .find(|(k, _)| *k == b"EXIF")
        .map(|(_, w)| &w[8..])
}

/// Berkas tanpa metadata. Berkas yang sudah bersih dikembalikan identik. Video tidak diubah.
pub fn strip(kind: Kind, bytes: &[u8]) -> Result<Vec<u8>, BadImage> {
    match kind {
        Kind::Jpeg => strip_jpeg(bytes),
        Kind::Png => strip_png(bytes),
        Kind::Webp => strip_webp(bytes),
        Kind::Mp4 => Ok(bytes.to_vec()),
    }
}

/// Koordinat GPS (lintang, bujur) dari metadata EXIF, bila ada.
pub fn gps(kind: Kind, bytes: &[u8]) -> Option<(f64, f64)> {
    let exif = match kind {
        Kind::Jpeg => jpeg_exif(bytes),
        Kind::Png => png_exif(bytes),
        Kind::Webp => webp_exif(bytes),
        Kind::Mp4 => None,
    }?;
    tiff_gps(exif)
}
