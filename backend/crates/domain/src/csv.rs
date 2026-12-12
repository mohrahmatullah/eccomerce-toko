//! Penulis baris CSV untuk ekspor admin (laporan, audit): kutip RFC 4180 dan netralisasi injeksi formula.
//! Sel teks yang diawali `=`, `+`, `-`, `@`, TAB, atau CR diawali `'` agar tidak dieksekusi spreadsheet;
//! angka (`Cell::Int`) tidak disentuh sehingga nilai negatif tetap angka.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cell {
    Text(String),
    Int(i64),
    Empty,
}

impl Cell {
    pub fn text(s: impl Into<String>) -> Self {
        Self::Text(s.into())
    }
    pub fn opt(s: Option<impl Into<String>>) -> Self {
        s.map_or(Self::Empty, |s| Self::Text(s.into()))
    }
}

fn neutralise(s: &str) -> String {
    if s.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{s}")
    } else {
        s.to_owned()
    }
}

fn quote(s: String) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s
    }
}

/// Satu baris CSV berakhiran CRLF.
pub fn row(cells: &[Cell]) -> String {
    let mut out = cells
        .iter()
        .map(|c| match c {
            Cell::Text(s) => quote(neutralise(s)),
            Cell::Int(n) => n.to_string(),
            Cell::Empty => String::new(),
        })
        .collect::<Vec<_>>()
        .join(",");
    out.push_str("\r\n");
    out
}
