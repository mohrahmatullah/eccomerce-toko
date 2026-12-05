//! Berkas contoh minimal buatan tangan untuk tes media (tidak perlu dapat didekode sebagai gambar utuh).
#![allow(dead_code)]

/// TIFF little-endian dengan IFD0: Orientation (opsional) dan pointer GPS (lat/lon + ref).
pub fn tiff_with_gps(lat: f64, lon: f64, orientation: Option<u16>) -> Vec<u8> {
    fn rat(deg: f64) -> [u32; 6] {
        let d = deg.abs().floor();
        let m = ((deg.abs() - d) * 60.0).floor();
        let s = ((deg.abs() - d) * 60.0 - m) * 60.0;
        [d as u32, 1, m as u32, 1, (s * 1000.0).round() as u32, 1000]
    }
    let mut ifd0: Vec<(u16, u16, u32, u32)> = vec![];
    if let Some(o) = orientation {
        ifd0.push((0x0112, 3, 1, u32::from(o)));
    }
    let n0 = ifd0.len() + 1;
    let gps_ifd_off = 8 + 2 + n0 as u32 * 12 + 4;
    ifd0.push((0x8825, 4, 1, gps_ifd_off));
    let mut b = vec![b'I', b'I', 42, 0, 8, 0, 0, 0];
    b.extend((ifd0.len() as u16).to_le_bytes());
    for (tag, ty, cnt, val) in &ifd0 {
        b.extend(tag.to_le_bytes());
        b.extend(ty.to_le_bytes());
        b.extend(cnt.to_le_bytes());
        b.extend(val.to_le_bytes());
    }
    b.extend(0u32.to_le_bytes());
    // GPS IFD: 4 entri; nilai rational di area data setelah IFD
    let data_off = gps_ifd_off + 2 + 4 * 12 + 4;
    b.extend(4u16.to_le_bytes());
    let lat_ref = if lat >= 0.0 { b'N' } else { b'S' };
    let lon_ref = if lon >= 0.0 { b'E' } else { b'W' };
    for (tag, ty, cnt, val) in [
        (1u16, 2u16, 2u32, u32::from(lat_ref)),
        (2, 5, 3, data_off),
        (3, 2, 2, u32::from(lon_ref)),
        (4, 5, 3, data_off + 24),
    ] {
        b.extend(tag.to_le_bytes());
        b.extend(ty.to_le_bytes());
        b.extend(cnt.to_le_bytes());
        b.extend(val.to_le_bytes());
    }
    b.extend(0u32.to_le_bytes());
    for v in rat(lat).into_iter().chain(rat(lon)) {
        b.extend(v.to_le_bytes());
    }
    b
}

fn jpeg_segment(marker: u8, payload: &[u8]) -> Vec<u8> {
    let mut v = vec![0xFF, marker];
    v.extend(((payload.len() + 2) as u16).to_be_bytes());
    v.extend(payload);
    v
}

pub fn jpeg_with_exif(tiff: Option<&[u8]>) -> Vec<u8> {
    let mut v = vec![0xFF, 0xD8];
    v.extend(jpeg_segment(0xE0, b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0"));
    if let Some(t) = tiff {
        let mut p = b"Exif\0\0".to_vec();
        p.extend(t);
        v.extend(jpeg_segment(0xE1, &p));
        v.extend(jpeg_segment(
            0xE1,
            b"http://ns.adobe.com/xap/1.0/\0<x:xmpmeta/>",
        ));
    }
    v.extend(jpeg_segment(0xDB, &[0u8; 65]));
    // SOS + data entropi + EOI
    v.extend(jpeg_segment(0xDA, &[1, 1, 0, 0, 63, 0]));
    v.extend([0x12, 0x34, 0xFF, 0x00, 0x56, 0xFF, 0xD9]);
    v
}

fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut v = (data.len() as u32).to_be_bytes().to_vec();
    v.extend(kind);
    v.extend(data);
    v.extend([0, 0, 0, 0]); // CRC tidak diperiksa oleh pembersih; dipertahankan apa adanya
    v
}

pub fn png_with_exif(tiff: Option<&[u8]>) -> Vec<u8> {
    let mut v = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    v.extend(png_chunk(b"IHDR", &[0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0]));
    if let Some(t) = tiff {
        v.extend(png_chunk(b"eXIf", t));
        v.extend(png_chunk(b"tEXt", b"Comment\0lokasi rumah"));
    }
    v.extend(png_chunk(b"IDAT", &[1, 2, 3]));
    v.extend(png_chunk(b"IEND", &[]));
    v
}

pub fn webp_with_exif(tiff: Option<&[u8]>) -> Vec<u8> {
    fn chunk(k: &[u8; 4], d: &[u8]) -> Vec<u8> {
        let mut v = k.to_vec();
        v.extend((d.len() as u32).to_le_bytes());
        v.extend(d);
        if d.len() % 2 == 1 {
            v.push(0);
        }
        v
    }
    let mut body = b"WEBP".to_vec();
    let flags = if tiff.is_some() { 0x08 } else { 0 };
    body.extend(chunk(b"VP8X", &[flags, 0, 0, 0, 0, 0, 0, 0, 0, 0]));
    body.extend(chunk(b"VP8 ", &[9u8; 10]));
    if let Some(t) = tiff {
        body.extend(chunk(b"EXIF", t));
    }
    let mut v = b"RIFF".to_vec();
    v.extend((body.len() as u32).to_le_bytes());
    v.extend(body);
    v
}

/// mp4 minimal: ftyp + moov(mvhd). `fragmented` = durasi mvhd 0 dan mehd di mvex.
pub fn mp4(duration_secs: u32, fragmented: bool) -> Vec<u8> {
    fn atom(k: &[u8; 4], d: &[u8]) -> Vec<u8> {
        let mut v = ((d.len() + 8) as u32).to_be_bytes().to_vec();
        v.extend(k);
        v.extend(d);
        v
    }
    let timescale = 1000u32;
    let dur = duration_secs * timescale;
    let mut mvhd = vec![0, 0, 0, 0]; // versi 0 + flags
    mvhd.extend([0u8; 8]); // creation, modification
    mvhd.extend(timescale.to_be_bytes());
    mvhd.extend(if fragmented { 0 } else { dur }.to_be_bytes());
    mvhd.extend([0u8; 80]);
    let mut moov = atom(b"mvhd", &mvhd);
    if fragmented {
        let mut mehd = vec![0, 0, 0, 0];
        mehd.extend(dur.to_be_bytes());
        moov.extend(atom(b"mvex", &atom(b"mehd", &mehd)));
    }
    let mut v = atom(b"ftyp", b"isom\0\0\x02\0isomiso2mp41");
    v.extend(atom(b"moov", &moov));
    v.extend(atom(b"mdat", &[0u8; 16]));
    v
}
