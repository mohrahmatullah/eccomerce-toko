//! store-onboarding-kyc 2.2/3.2/3.3: aturan murni NIK, nama, slug, jam, tarif, radius.
use domain::store_rules::*;
use serde_json::json;

#[test]
fn nik_16_digit_provinsi_dan_tanggal() {
    assert!(valid_nik("3173014107900001")); // DKI, perempuan tgl 1 (41), bulan 07
    assert!(valid_nik("3573010101900001"));
    assert!(!valid_nik("317301410790000")); // 15 digit
    assert!(!valid_nik("31730141079000011")); // 17 digit
    assert!(!valid_nik("317301410790000a"));
    assert!(!valid_nik("9973010101900001")); // provinsi tak dikenal
    assert!(!valid_nik("3173010113900001")); // bulan 13
    assert!(!valid_nik("3173013207900001")); // tanggal 32
    assert_eq!(last4("3173014107900001"), "0001");
}

#[test]
fn nama_dan_slug() {
    assert!(valid_store_name("Abc") && valid_store_name("  Warung Bu Sri "));
    assert!(!valid_store_name("Ab") && !valid_store_name(&"x".repeat(61)));
    assert_eq!(slugify("Warung Bu Sri!!"), "warung-bu-sri");
    assert_eq!(slugify("***"), "toko");
}

#[test]
fn radius_batas_inklusif() {
    assert!(radius_in_bounds(500, 500, 5000) && radius_in_bounds(5000, 500, 5000));
    assert!(!radius_in_bounds(499, 500, 5000) && !radius_in_bounds(5001, 500, 5000));
}

#[test]
fn jam_tanpa_tumpang_tindih() {
    let s = |d, o, c| HourSlot {
        weekday: d,
        open: o,
        close: c,
    };
    assert!(hours_valid(&[
        s(0, 480, 720),
        s(0, 780, 1020),
        s(1, 480, 720)
    ]));
    assert!(hours_valid(&[s(0, 480, 720), s(0, 720, 900)])); // bersentuhan boleh
    assert!(!hours_valid(&[s(0, 480, 720), s(0, 700, 900)]));
    assert!(!hours_valid(&[s(0, 720, 720)]));
    assert!(!hours_valid(&[s(7, 1, 2)]));
    assert_eq!(parse_hhmm("08:30"), Some(510));
    assert_eq!(parse_hhmm("24:00"), None);
    assert_eq!(parse_hhmm("8:30"), None);
}

#[test]
fn tarif_bertingkat() {
    assert!(fee_tiers_valid(
        &json!([{"up_to_m":1000,"fee":0},{"up_to_m":3000,"fee":5000}])
    ));
    assert!(!fee_tiers_valid(&json!([])));
    assert!(!fee_tiers_valid(
        &json!([{"up_to_m":3000,"fee":0},{"up_to_m":1000,"fee":5000}])
    ));
    assert!(!fee_tiers_valid(&json!([{"up_to_m":1000,"fee":-1}])));
    assert!(!fee_tiers_valid(&json!([{"up_to_m":1000,"fee":0,"x":1}])));
    assert!(!fee_tiers_valid(&json!({"up_to_m":1000})));
}
