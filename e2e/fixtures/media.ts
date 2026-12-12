// media-upload-pipeline 3.1: berkas uji dibangkitkan di memori (tanpa biner besar di repo).
import { createHash } from 'node:crypto';

export const sha256 = (b: Buffer): string => createHash('sha256').update(b).digest('hex');

function rationals(deg: number): number[] {
  const d = Math.floor(Math.abs(deg));
  const m = Math.floor((Math.abs(deg) - d) * 60);
  const s = ((Math.abs(deg) - d) * 60 - m) * 60;
  return [d, 1, m, 1, Math.round(s * 1000), 1000];
}

/** TIFF little-endian: Orientation (opsional) + IFD GPS (lat/lon + ref). */
export function tiffWithGps(lat: number, lon: number, orientation?: number): Buffer {
  const u16 = (n: number) => { const b = Buffer.alloc(2); b.writeUInt16LE(n); return b; };
  const u32 = (n: number) => { const b = Buffer.alloc(4); b.writeUInt32LE(n); return b; };
  const ifd0: Array<[number, number, number, number]> = [];
  if (orientation !== undefined) ifd0.push([0x0112, 3, 1, orientation]);
  const gpsOff = 8 + 2 + (ifd0.length + 1) * 12 + 4;
  ifd0.push([0x8825, 4, 1, gpsOff]);
  const parts: Buffer[] = [Buffer.from([0x49, 0x49, 42, 0, 8, 0, 0, 0]), u16(ifd0.length)];
  for (const [t, ty, c, v] of ifd0) parts.push(u16(t), u16(ty), u32(c), u32(v));
  parts.push(u32(0));
  const dataOff = gpsOff + 2 + 4 * 12 + 4;
  parts.push(u16(4));
  for (const [t, ty, c, v] of [
    [1, 2, 2, (lat >= 0 ? 'N' : 'S').charCodeAt(0)],
    [2, 5, 3, dataOff],
    [3, 2, 2, (lon >= 0 ? 'E' : 'W').charCodeAt(0)],
    [4, 5, 3, dataOff + 24],
  ]) parts.push(u16(t), u16(ty), u32(c), u32(v));
  parts.push(u32(0));
  for (const v of [...rationals(lat), ...rationals(lon)]) parts.push(u32(v));
  return Buffer.concat(parts);
}

function seg(marker: number, payload: Buffer): Buffer {
  const head = Buffer.from([0xff, marker, 0, 0]);
  head.writeUInt16BE(payload.length + 2, 2);
  return Buffer.concat([head, payload]);
}

/** JPEG minimal ber-EXIF/XMP; `padTo` menambah byte nol setelah EOI agar mencapai ukuran tertentu. */
export function jpeg(opts: { exif?: Buffer; padTo?: number } = {}): Buffer {
  const parts = [Buffer.from([0xff, 0xd8]), seg(0xe0, Buffer.from('JFIF\0\x01\x01\0\0\x01\0\x01\0\0', 'latin1'))];
  if (opts.exif) {
    parts.push(seg(0xe1, Buffer.concat([Buffer.from('Exif\0\0', 'latin1'), opts.exif])));
    parts.push(seg(0xe1, Buffer.from('http://ns.adobe.com/xap/1.0/\0<x:xmpmeta/>', 'latin1')));
  }
  parts.push(seg(0xdb, Buffer.alloc(65)), seg(0xda, Buffer.from([1, 1, 0, 0, 63, 0])));
  parts.push(Buffer.from([0x12, 0x34, 0xff, 0x00, 0x56, 0xff, 0xd9]));
  const base = Buffer.concat(parts);
  return opts.padTo && opts.padTo > base.length ? Buffer.concat([base, Buffer.alloc(opts.padTo - base.length)]) : base;
}

export function webp(padTo?: number): Buffer {
  const chunk = (k: string, d: Buffer) => {
    const h = Buffer.alloc(8); h.write(k, 0, 'latin1'); h.writeUInt32LE(d.length, 4);
    return Buffer.concat([h, d, d.length % 2 ? Buffer.alloc(1) : Buffer.alloc(0)]);
  };
  const body = Buffer.concat([Buffer.from('WEBP'), chunk('VP8X', Buffer.alloc(10)), chunk('VP8 ', Buffer.alloc(10, 9))]);
  const head = Buffer.alloc(8); head.write('RIFF', 0, 'latin1'); head.writeUInt32LE(body.length, 4);
  const base = Buffer.concat([head, body]);
  return padTo && padTo > base.length ? Buffer.concat([base, Buffer.alloc(padTo - base.length)]) : base;
}

/** mp4 minimal (ftyp + moov/mvhd + mdat); durasi `secs` detik, total sekitar `totalBytes`. */
export function mp4(secs: number, totalBytes = 1024): Buffer {
  const atom = (k: string, d: Buffer) => { const h = Buffer.alloc(8); h.writeUInt32BE(d.length + 8); h.write(k, 4, 'latin1'); return Buffer.concat([h, d]); };
  const mvhd = Buffer.alloc(100);
  mvhd.writeUInt32BE(1000, 12);
  mvhd.writeUInt32BE(secs * 1000, 16);
  const ftyp = atom('ftyp', Buffer.from('isom\0\0\x02\0isomiso2mp41', 'latin1'));
  const moov = atom('moov', atom('mvhd', mvhd));
  const used = ftyp.length + moov.length + 8;
  return Buffer.concat([ftyp, moov, atom('mdat', Buffer.alloc(Math.max(16, totalBytes - used)))]);
}

/** Berkas executable (ELF) yang diberi nama .jpg. */
export function fakeJpeg(): Buffer {
  return Buffer.concat([Buffer.from([0x7f, 0x45, 0x4c, 0x46, 2, 1, 1, 0]), Buffer.alloc(2000, 1)]);
}

export const contains = (hay: Buffer, needle: string | Buffer): boolean => hay.includes(needle);
