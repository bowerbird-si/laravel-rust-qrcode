//! Payment QR rendering through the Laravel generator.

use laravel_rust_qrcode::{
    EncodeError, Encoding, Error, ErrorCorrection, Format, Generator, Renderer,
    payload::{EpcSepa, PayloadError},
};

#[test]
fn generates_sepa_png_using_utf8_and_level_m_without_changing_generator_options() {
    let note = "é".repeat(120);
    let transfer = EpcSepa::new("Café Example", "BE59000000012326")
        .amount_cents(1_234)
        .remittance_text(&note);
    let info = "I".repeat(331 - transfer.payload().unwrap().len() - 1);
    let transfer = transfer.information(&info);
    let payload = transfer.payload().unwrap();
    assert_eq!(payload.len(), 331);
    let generator = Generator::new()
        .format(Format::Png)
        .size(385)
        .margin(4)
        .encoding(Encoding::Latin1)
        .error_correction(ErrorCorrection::High);
    let image = generator.generate_sepa(&transfer).unwrap();
    let expected = Renderer::new()
        .format(Format::Png)
        .size(385)
        .margin(4)
        .render(&laravel_rust_qrcode::QrCode::encode_sepa(&transfer).unwrap())
        .unwrap();
    assert_eq!(image.content_type(), "image/png");
    assert_eq!(image.as_bytes(), expected.as_bytes());
    let mut reader = png::Decoder::new(std::io::Cursor::new(image.as_bytes()))
        .read_info()
        .unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let frame = reader.next_frame(&mut pixels).unwrap();
    assert_eq!((frame.width, frame.height), (385, 385));
    let mut raster =
        rqrr::PreparedImage::prepare_from_bitmap(385, 385, |x, y| pixels[y * frame.line_size + 4 * x] < 128);
    let grids = raster.detect_grids();
    assert_eq!(grids.len(), 1);
    let mut decoded = Vec::new();
    let meta = grids[0].decode_to(&mut decoded).unwrap();
    assert_eq!(meta.ecc_level, 0b00); // QR format bits for level M.
    assert_eq!(meta.version.to_size(), 69); // Version 13.
    assert_eq!(decoded, payload.as_bytes());

    assert_ne!(image.as_bytes(), generator.generate(&payload).unwrap().as_bytes());
    let invalid = EpcSepa::new("Example Shop", "not-an-iban");
    assert!(matches!(
        generator.generate_sepa(&invalid),
        Err(Error::Encode(EncodeError::Payload(PayloadError::SepaIban)))
    ));
}

#[cfg(feature = "sepa")]
#[test]
fn adapter_feature_exposes_typed_constructor_and_ogm() {
    use laravel_rust_qrcode::payload::{Iban, Ogm};

    let account = Iban::parse("BE59 0000 0001 2326").unwrap();
    let reference = Ogm::from_base("0000000123").unwrap();
    let transfer = EpcSepa::from_iban("Example Shop", &account)
        .amount_cents(1_234)
        .ogm_reference(&reference);
    let image = Generator::new()
        .format(Format::Png)
        .size(300)
        .margin(4)
        .generate_sepa(&transfer);
    assert!(image.is_ok());
}
