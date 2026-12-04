//! Verifies the encoder against the pinned PHP fixtures and an independent QR decoder.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use laravel_rust_qrcode_core::{
    EncodeError, Encoder, Encoding, EncodingError, ErrorCorrection, Mode, QrCode,
};
use serde::Deserialize;

#[derive(Deserialize)]
struct Fixtures {
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    id: String,
    out: Oracle,
}

#[derive(Deserialize)]
struct Oracle {
    source_b64: String,
    encoding: String,
    ecc: String,
    #[serde(flatten)]
    outcome: Outcome,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Outcome {
    Encoded {
        segment_b64: String,
        mode: String,
        eci: Option<u8>,
        mask: u8,
        version: u8,
        modules: Vec<String>,
    },
    Failed {
        error: PhpError,
    },
}

#[derive(Deserialize)]
struct PhpError {
    class: String,
    message: String,
}

struct Reader<'a>(&'a QrCode);

impl rqrr::BitGrid for Reader<'_> {
    fn size(&self) -> usize {
        self.0.width()
    }

    fn bit(&self, y: usize, x: usize) -> bool {
        self.0.is_dark(x, y).unwrap_or(false)
    }
}

fn decode(symbol: &QrCode, case: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    rqrr::Grid::new(Reader(symbol))
        .decode_to(&mut bytes)
        .unwrap_or_else(|error| panic!("{case}: decoder failed: {error}"));
    bytes
}

#[test]
fn matches_php_payloads_and_controlled_matrices() {
    let fixtures: Fixtures =
        serde_json::from_str(include_str!("../../../conformance/fixtures/encoding.json")).unwrap();
    for Case { id, out } in fixtures.cases {
        let source = STANDARD.decode(&out.source_b64).unwrap();
        let text = std::str::from_utf8(&source);
        let correction = out.ecc.parse::<ErrorCorrection>().unwrap();
        let encoding = out.encoding.parse::<Encoding>();
        let (text, encoding) = match (text, encoding) {
            (Err(_), _) if id == "invalid-source-ff" => {
                let Outcome::Failed { error } = out.outcome else {
                    panic!("{id}: missing PHP error")
                };
                assert!(error.message.contains("Could not encode"), "{id}");
                continue;
            }
            (_, Err(EncodingError::Unsupported(_))) if id == "big5-label" => {
                let Outcome::Encoded { mode, .. } = out.outcome else {
                    panic!("{id}: PHP should encode BIG5")
                };
                assert_eq!(mode, "byte", "{id}");
                continue;
            }
            (_, Err(EncodingError::Unsupported(_)))
                if matches!(
                    id.as_str(),
                    "iso8859-12-numeric" | "iso8859-12-byte" | "unknown-encoding-byte"
                ) =>
            {
                continue;
            }
            (Ok(text), Ok(encoding)) => (text, encoding),
            input => panic!("{id}: invalid fixture input: {input:?}"),
        };
        let encoder = Encoder::new().encoding(encoding).error_correction(correction);
        let native = encoder.encode(text);
        match out.outcome {
            Outcome::Encoded {
                segment_b64,
                mode,
                eci,
                mask,
                version,
                modules,
            } => {
                let native = native.unwrap_or_else(|error| panic!("{id}: {error}"));
                let expected_bytes = STANDARD.decode(segment_b64).unwrap();
                assert_eq!(decode(&native, &id), expected_bytes, "{id}: decoded bytes");
                assert_eq!(native.error_correction(), correction, "{id}: ECC");
                if id == "shift-jis-mixed" {
                    assert_eq!((eci, native.eci()), (None, Some(20)), "{id}");
                    continue;
                }
                if id == "shift-jis-underscore-kanji" {
                    assert_eq!((mode.as_str(), native.mode()), ("byte", Mode::Kanji), "{id}");
                    assert_eq!((eci, native.eci()), (Some(20), None), "{id}");
                    continue;
                }
                assert_eq!(
                    native.mode(),
                    match mode.as_str() {
                        "numeric" => Mode::Numeric,
                        "alphanumeric" => Mode::Alphanumeric,
                        "byte" => Mode::Byte,
                        "kanji" => Mode::Kanji,
                        mode => panic!("{id}: unknown mode {mode}"),
                    },
                    "{id}: mode"
                );
                assert_eq!(native.eci(), eci, "{id}: ECI");
                let expected_native = match id.as_str() {
                    "numeric" | "iso-8859-15" | "windows-1256" | "euc-kr" => (1, 7),
                    "exact-fit-m" => (1, 2),
                    "ecc-q" | "ascii" => (1, 0),
                    "iso-8859-7" => (1, 1),
                    "windows-1251" | "gbk" => (1, 6),
                    _ => (version, mask),
                };
                assert_eq!(
                    (native.version(), native.mask()),
                    expected_native,
                    "{id}: automatic policy"
                );

                let controlled = encoder.version(version).mask(mask).encode(text).unwrap();
                assert_eq!(controlled.width(), modules.len(), "{id}: width");
                for (y, row) in modules.iter().enumerate() {
                    let actual: String = (0..controlled.width())
                        .map(|x| {
                            if controlled.is_dark(x, y).unwrap() {
                                '1'
                            } else {
                                '0'
                            }
                        })
                        .collect();
                    assert_eq!(&actual, row, "{id}: module row {y}");
                }
            }
            Outcome::Failed { error } => match id.as_str() {
                "empty" => assert_eq!(native.unwrap_err(), EncodeError::Empty, "{id}"),
                "euc-kr-extension" | "windows-1252-control" => {
                    assert!(error.message.contains("Could not encode"), "{id}");
                    let expected: &[u8] = if id == "euc-kr-extension" {
                        &[0x81, 0x41]
                    } else {
                        &[0x81]
                    };
                    assert_eq!(decode(&native.unwrap(), &id), expected, "{id}");
                }
                "unrepresentable" => {
                    assert!(
                        matches!(
                            native,
                            Err(EncodeError::Encoding(EncodingError::Unrepresentable(_)))
                        ),
                        "{id}"
                    );
                }
                "too-long" => assert_eq!(native.unwrap_err(), EncodeError::TooLong, "{id}"),
                "shift-jis-broken-kanji" => {
                    assert_eq!(error.class, "TypeError", "{id}");
                    let native = native.unwrap();
                    assert_eq!(native.mode(), Mode::Kanji, "{id}");
                    assert_eq!(decode(&native, &id), [0x8a, 0xbf, 0x8e, 0x9a], "{id}");
                }
                "shift-jis-broken-mixed-even" | "shift-jis-broken-ascii-even" => {
                    assert_eq!(error.class, "TypeError", "{id}");
                    let native = native.unwrap();
                    assert_eq!(native.eci(), Some(20), "{id}");
                    let expected: &[u8] = if id == "shift-jis-broken-mixed-even" {
                        &[b'A', b'B', 0x93, 0xfa]
                    } else {
                        b"AB"
                    };
                    assert_eq!(decode(&native, &id), expected, "{id}");
                }
                _ => panic!("{id}: untested PHP error {}", error.class),
            },
        }
    }
}

#[test]
fn scans_native_binary_input() {
    let bytes = [0xff, 0x00, 0x81, 0x90];
    let symbol = Encoder::new().encode_bytes(&bytes).unwrap();
    assert_eq!(decode(&symbol, "native-binary"), bytes);
}

#[test]
fn rejects_invalid_controls() {
    assert_eq!(
        Encoder::new().version(41).encode("example").unwrap_err(),
        EncodeError::InvalidVersion(41)
    );
    assert_eq!(
        Encoder::new().mask(8).encode("example").unwrap_err(),
        EncodeError::InvalidMask(8)
    );
}

#[test]
fn parses_correction_labels() {
    assert_eq!("l".parse(), Ok(ErrorCorrection::Low));
    assert_eq!("M".parse(), Ok(ErrorCorrection::Medium));
    assert_eq!("q".parse(), Ok(ErrorCorrection::Quartile));
    assert_eq!("H".parse(), Ok(ErrorCorrection::High));
    assert!("unknown".parse::<ErrorCorrection>().is_err());
}

#[test]
fn bounds_the_encoded_payload_instead_of_the_source_byte_count() {
    let source = "€".repeat(2800);
    let symbol = Encoder::new()
        .encoding(Encoding::Windows1252)
        .encode(&source)
        .unwrap();
    assert_eq!(decode(&symbol, "large-transcoded-payload"), vec![0x80; 2800]);
}
