//! EPC069-12 payload and symbol tests.

use laravel_rust_qrcode_core::{
    EncodeError, ErrorCorrection, Mode, QrCode,
    payload::{EpcSepa, PayloadError},
};

const IBAN: &str = "BE59000000012326";
const NAME: &str = "Example Shop";

#[test]
fn emits_version_002_with_only_required_lines() {
    assert_eq!(
        EpcSepa::new(NAME, IBAN).payload().unwrap(),
        "BCD\n002\n1\nSCT\n\nExample Shop\nBE59000000012326"
    );
}

#[test]
fn preserves_optional_line_positions_and_utf8() {
    let transfer = EpcSepa::new("Café Example", IBAN)
        .bic("TESTBEBBXXX")
        .amount_cents(1_234)
        .purpose("GDDS")
        .structured_reference("RF63INV1042")
        .information("Invoice 1042");
    assert_eq!(
        transfer.payload().unwrap(),
        "BCD\n002\n1\nSCT\nTESTBEBBXXX\nCafé Example\nBE59000000012326\nEUR12.34\nGDDS\nRF63INV1042\n\nInvoice 1042"
    );
    let note = EpcSepa::new(NAME, IBAN)
        .bic("TESTBEBB")
        .remittance_text("Café 1042");
    assert_eq!(
        note.payload().unwrap(),
        "BCD\n002\n1\nSCT\nTESTBEBB\nExample Shop\nBE59000000012326\n\n\n\nCafé 1042"
    );
}

#[test]
fn rejects_both_remittance_fields() {
    let transfer = EpcSepa::new(NAME, IBAN)
        .structured_reference("REF1042")
        .remittance_text("Invoice 1042");
    assert_eq!(transfer.payload(), Err(PayloadError::SepaRemittanceConflict));
}

#[test]
fn validates_and_formats_cents_exactly() {
    for (cents, expected) in [
        (1, "EUR0.01"),
        (100, "EUR1.00"),
        (99_999_999_999, "EUR999999999.99"),
    ] {
        assert_eq!(
            EpcSepa::new(NAME, IBAN)
                .amount_cents(cents)
                .payload()
                .unwrap()
                .lines()
                .last(),
            Some(expected)
        );
    }
    for cents in [0, 100_000_000_000, u64::MAX] {
        assert_eq!(
            EpcSepa::new(NAME, IBAN).amount_cents(cents).payload(),
            Err(PayloadError::SepaAmount)
        );
    }
}

#[test]
fn validates_bic_purpose_and_electronic_iban() {
    let transfer = EpcSepa::new(NAME, IBAN);
    for bic in ["TESTBEB", "TESTBEBBX", "TESTBEBBXXX1", "TESTBÉBX", "TEST-BEB"] {
        assert_eq!(transfer.clone().bic(bic).payload(), Err(PayloadError::SepaBic));
    }
    for purpose in ["ABCDE", "A-B", "É"] {
        assert_eq!(
            transfer.clone().purpose(purpose).payload(),
            Err(PayloadError::SepaPurpose)
        );
    }
    for iban in [
        "",
        "BE59000000012327",
        "be59000000012326",
        "BE59 0000 0001 2326",
        "B159000000012326",
        "BEAA000000012326",
        "BE590000000é2326",
        "BE590000000123",
        "BE590000000123260000000000000000000",
        "ZZ99000000000085", // Remainder 1 but check digits above 98.
    ] {
        assert_eq!(
            EpcSepa::new(NAME, iban).payload(),
            Err(PayloadError::SepaIban),
            "{iban}"
        );
    }
    // Raw validation is country-independent, including at the ISO length limits.
    for iban in ["ZZ6600000000000", "ZZ66000000000000000000000000000000"] {
        assert!(EpcSepa::new(NAME, iban).payload().is_ok(), "{iban}");
    }
}

#[test]
fn enforces_character_limits_and_rejects_blank_names() {
    for name in ["", " \u{a0}", &"é".repeat(71)] {
        assert_eq!(
            EpcSepa::new(name, IBAN).payload(),
            Err(PayloadError::SepaBeneficiary)
        );
    }
    assert!(EpcSepa::new(&"é".repeat(70), IBAN).payload().is_ok());
    let transfer = EpcSepa::new(NAME, IBAN);
    assert!(
        transfer
            .clone()
            .structured_reference(&"R".repeat(35))
            .purpose("A1b2")
            .payload()
            .is_ok()
    );
    assert!(
        transfer
            .clone()
            .remittance_text(&"N".repeat(140))
            .information(&"I".repeat(70))
            .payload()
            .is_ok()
    );
    assert_eq!(
        transfer.clone().structured_reference(&"R".repeat(36)).payload(),
        Err(PayloadError::SepaStructuredReference)
    );
    assert_eq!(
        transfer.clone().remittance_text(&"N".repeat(141)).payload(),
        Err(PayloadError::SepaRemittanceText)
    );
    assert_eq!(
        transfer.information(&"I".repeat(71)).payload(),
        Err(PayloadError::SepaInformation)
    );
}

#[test]
fn rejects_controls_and_line_separators_in_every_text_field() {
    for injection in ["\r", "\n", "\t", "\0", "\u{7f}", "\u{85}", "\u{2028}", "\u{2029}"] {
        let transfer = EpcSepa::new(NAME, IBAN);
        let text = format!("ABC{injection}DEFG");
        for (invalid, error) in [
            (EpcSepa::new(&text, IBAN), PayloadError::SepaBeneficiary),
            (EpcSepa::new(NAME, &text), PayloadError::SepaIban),
            (transfer.clone().bic(&text), PayloadError::SepaBic),
            (transfer.clone().purpose(injection), PayloadError::SepaPurpose),
            (
                transfer.clone().structured_reference(&text),
                PayloadError::SepaStructuredReference,
            ),
            (
                transfer.clone().remittance_text(&text),
                PayloadError::SepaRemittanceText,
            ),
            (transfer.information(&text), PayloadError::SepaInformation),
        ] {
            assert_eq!(invalid.payload(), Err(error), "{injection:?}");
        }
    }
}

#[test]
fn enforces_utf8_byte_ceiling_and_fits_version_13_at_level_m() {
    let transfer = EpcSepa::new(NAME, IBAN);
    let note = "é".repeat(120);
    let before_info = transfer.clone().remittance_text(&note).payload().unwrap();
    let information = "I".repeat(331 - before_info.len() - 1);
    let at_limit = transfer.clone().remittance_text(&note).information(&information);
    assert_eq!(at_limit.payload().unwrap().len(), 331);
    let symbol = QrCode::encode_sepa(&at_limit).unwrap();
    assert_eq!(symbol.version(), 13);
    assert_eq!(symbol.error_correction(), ErrorCorrection::Medium);
    assert_eq!(symbol.mode(), Mode::Byte);
    assert_eq!(symbol.eci(), None);

    let too_much = format!("{information}I");
    let above_limit = transfer.remittance_text(&note).information(&too_much);
    assert_eq!(above_limit.payload(), Err(PayloadError::SepaTooLong));
    assert!(matches!(
        QrCode::encode_sepa(&above_limit),
        Err(EncodeError::Payload(PayloadError::SepaTooLong))
    ));
}

#[cfg(feature = "sepa")]
#[test]
fn accepts_typed_iban_and_formats_belgian_ogm() {
    use laravel_rust_iban_core::Iban;
    use laravel_rust_ogm::Ogm;

    let iban = Iban::parse("BE59 0000 0001 2326").unwrap();
    let ogm = Ogm::from_base("0000000123").unwrap();
    let transfer = EpcSepa::from_iban(NAME, &iban)
        .amount_cents(1_234)
        .ogm_reference(&ogm);
    assert_eq!(
        transfer.payload().unwrap(),
        "BCD\n002\n1\nSCT\n\nExample Shop\nBE59000000012326\nEUR12.34\n\n+++000/0000/12326+++"
    );
    assert_eq!(
        transfer.remittance_text("Invoice 1042").payload(),
        Err(PayloadError::SepaRemittanceConflict)
    );
}
