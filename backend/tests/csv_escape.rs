//! admin-console 2.11: penulis CSV laporan/audit: kutip RFC 4180 dan netralisasi formula spreadsheet.

use domain::csv::{row, Cell};

#[test]
fn formula_prefixes_are_neutralised_with_a_quote() {
    for lead in ["=", "+", "-", "@", "\t", "\r"] {
        let cell = format!("{lead}SUM(A1)");
        let out = row(&[Cell::Text(cell.clone())]);
        assert!(
            out.starts_with('\'') || out.starts_with("\"'"),
            "{cell:?} -> {out:?}"
        );
        assert!(out.contains(&format!("'{lead}")), "{cell:?} -> {out:?}");
    }
}

#[test]
fn plain_text_and_numbers_are_untouched_even_when_negative() {
    assert_eq!(
        row(&[Cell::Text("Budi".into()), Cell::Int(12500), Cell::Int(-3)]),
        "Budi,12500,-3\r\n"
    );
    assert_eq!(
        row(&[Cell::Text("a-b".into()), Cell::Text("x=y".into())]),
        "a-b,x=y\r\n"
    );
}

#[test]
fn quotes_commas_and_newlines_are_quoted_and_doubled() {
    assert_eq!(row(&[Cell::Text("a,b".into())]), "\"a,b\"\r\n");
    assert_eq!(
        row(&[Cell::Text("kata \"x\"".into())]),
        "\"kata \"\"x\"\"\"\r\n"
    );
    assert_eq!(
        row(&[Cell::Text("baris1\nbaris2".into())]),
        "\"baris1\nbaris2\"\r\n"
    );
}

#[test]
fn empty_and_missing_values_are_empty_cells() {
    assert_eq!(
        row(&[Cell::Text(String::new()), Cell::Empty, Cell::Int(0)]),
        ",,0\r\n"
    );
}

#[test]
fn escaped_formula_with_a_comma_stays_one_quoted_cell() {
    assert_eq!(row(&[Cell::Text("=1,2".into())]), "\"'=1,2\"\r\n");
}
