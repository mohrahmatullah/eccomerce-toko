//! Jaring pengaman log (SEC, auth-rbac-isolation M06): menyamarkan password, OTP, token, dan NIK bila suatu
//! baris log memuatnya. Kode tidak boleh menulis rahasia ke log sejak awal; ini lapisan terakhir, bukan izin.

use std::io::Write;

const MASK: &str = "[REDACTED]";
/// Nama kunci (tanpa membedakan huruf besar/kecil) yang nilainya selalu disamarkan.
const KEYS: [&str; 11] = [
    "new_password",
    "current_password",
    "password",
    "otp_code",
    "otp",
    "refresh_token",
    "access_token",
    "mfa_token",
    "token",
    "secret",
    "nik",
];

fn is_token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '=' | '+' | '/')
}

/// Ganti token berpola JWT (`eyJ…` dengan minimal dua titik) dan nilai setelah `Bearer `.
fn mask_tokens(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while !rest.is_empty() {
        let lower = rest.to_ascii_lowercase();
        let jwt = rest.find("eyJ");
        let bearer = lower.find("bearer ").map(|i| i + "bearer ".len());
        let (start, kind_jwt) = match (jwt, bearer) {
            (Some(a), Some(b)) if a < b => (a, true),
            (Some(a), None) => (a, true),
            (_, Some(b)) => (b, false),
            (None, None) => break,
        };
        let tail = &rest[start..];
        let len = tail
            .char_indices()
            .find(|(_, c)| !is_token_char(*c))
            .map_or(tail.len(), |(i, _)| i);
        let word = &tail[..len];
        out.push_str(&rest[..start]);
        if (kind_jwt && word.matches('.').count() >= 2) || (!kind_jwt && !word.is_empty()) {
            out.push_str(MASK);
        } else {
            out.push_str(word);
        }
        rest = &tail[len..];
    }
    out.push_str(rest);
    out
}

/// Samarkan nilai di belakang `kunci=` / `kunci:` / `"kunci":"…"`.
fn mask_key(s: &str, key: &str) -> String {
    let lower = s.to_ascii_lowercase();
    let mut out = String::with_capacity(s.len());
    let mut at = 0;
    while let Some(rel) = lower[at..].find(key) {
        let k_start = at + rel;
        let k_end = k_start + key.len();
        let b = s.as_bytes();
        let mut i = k_end;
        if i < b.len() && b[i] == b'"' {
            i += 1;
        }
        if i >= b.len() || !matches!(b[i], b'=' | b':') {
            out.push_str(&s[at..k_end]);
            at = k_end;
            continue;
        }
        i += 1;
        while i < b.len() && b[i] == b' ' {
            i += 1;
        }
        let quoted = i < b.len() && b[i] == b'"';
        if quoted {
            i += 1;
        }
        let v_start = i;
        while i < b.len() {
            let stop = if quoted {
                b[i] == b'"'
            } else {
                matches!(b[i], b' ' | b',' | b'}' | b'&' | b'\n' | b'"' | b')')
            };
            if stop {
                break;
            }
            i += 1;
        }
        out.push_str(&s[at..v_start]);
        out.push_str(MASK);
        at = i;
    }
    out.push_str(&s[at..]);
    out
}

/// Deret tepat 16 digit (NIK) menjadi `[REDACTED_NIK]`.
fn mask_nik(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() {
            let start = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            if i - start == 16 {
                out.push_str("[REDACTED_NIK]");
            } else {
                out.push_str(&s[start..i]);
            }
        } else {
            let ch = s[i..].chars().next().unwrap_or(' ');
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

/// Samarkan pola sensitif dalam satu potongan teks log.
pub fn scrub(line: &str) -> String {
    let mut s = mask_tokens(line);
    for key in KEYS {
        s = mask_key(&s, key);
    }
    mask_nik(&s)
}

/// Writer yang menampung keluaran lalu menulisnya sudah disamarkan saat `flush`/`drop`.
pub struct RedactingWriter<W: Write> {
    inner: W,
    buf: Vec<u8>,
}

impl<W: Write> RedactingWriter<W> {
    pub fn new(inner: W) -> Self {
        Self {
            inner,
            buf: Vec::new(),
        }
    }

    fn drain(&mut self) -> std::io::Result<()> {
        if self.buf.is_empty() {
            return Ok(());
        }
        let text = String::from_utf8_lossy(&self.buf).into_owned();
        self.buf.clear();
        self.inner.write_all(scrub(&text).as_bytes())
    }
}

impl<W: Write> Write for RedactingWriter<W> {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.buf.extend_from_slice(data);
        Ok(data.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.drain()?;
        self.inner.flush()
    }
}

impl<W: Write> Drop for RedactingWriter<W> {
    fn drop(&mut self) {
        let _ = self.drain();
        let _ = self.inner.flush();
    }
}

/// `MakeWriter` untuk `tracing_subscriber::fmt`: membungkus setiap writer dengan penyamaran.
#[derive(Clone)]
pub struct Redacting<M>(pub M);

impl<'a, M> tracing_subscriber::fmt::MakeWriter<'a> for Redacting<M>
where
    M: tracing_subscriber::fmt::MakeWriter<'a>,
{
    type Writer = RedactingWriter<M::Writer>;
    fn make_writer(&'a self) -> Self::Writer {
        RedactingWriter::new(self.0.make_writer())
    }
}
