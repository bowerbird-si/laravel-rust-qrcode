//! Verified recipes from `docs/cookbook.md`.

use laravel::{Application, container::Inject, http::Response, testing::MakesHttpRequests};
use laravel_rust_qrcode::{
    Color, Encoder, Encoding, ErrorCorrection, Format, Generator, Mode, QrCodeFactory, QrCodeServiceProvider,
    payload::{BitcoinOptions, EpcSepa, Wifi, WifiSecurity, btc, email, geo},
};

#[test]
fn recipe_wifi_svg_and_png() {
    let payload = Wifi::new("Office;Guest")
        .security(WifiSecurity::Wpa, Some("coffee:2026"))
        .hidden(false)
        .payload();
    assert_eq!(payload, r"WIFI:T:WPA;S:Office\;Guest;P:coffee\:2026;H:false;;");

    let base = Generator::new()
        .encoding(Encoding::Utf8)
        .error_correction(ErrorCorrection::Medium)
        .margin(4);

    let svg = base
        .clone()
        .format(Format::Svg)
        .size(240)
        .generate(&payload)
        .unwrap();
    let png = base.format(Format::Png).size(240).generate(&payload).unwrap();

    assert!(svg.as_svg().is_some());
    assert_eq!(png.content_type(), "image/png");
    assert!(png.as_bytes().starts_with(b"\x89PNG\r\n\x1a\n"));
}

async fn ticket_qr(qr: Inject<QrCodeFactory>) -> laravel::Result<Response> {
    Ok(qr
        .builder()
        .format(Format::Png)
        .size(200)
        .margin(4)
        .response("https://example.test/tickets/42")?)
}

#[tokio::test]
async fn recipe_laravel_png_route() {
    let app = Application::configure()
        .with_providers(|providers| {
            providers.add(QrCodeServiceProvider);
        })
        .with_routing(|routing, _| {
            routing.routes(|routes| {
                routes.get("/tickets/42.png", ticket_qr);
            });
        })
        .create();

    app.get("/tickets/42.png")
        .await
        .assert_ok()
        .assert_header("content-type", "image/png");
}

#[cfg(feature = "minijinja")]
#[tokio::test]
async fn recipe_minijinja_template_helpers() {
    use std::collections::BTreeMap;

    let root = std::env::temp_dir().join(format!("laravel-rust-qrcode-cookbook-{}", std::process::id()));
    let views = root.join("resources/views");
    std::fs::create_dir_all(&views).unwrap();
    std::fs::write(
        views.join("badge.html"),
        r#"<div class="qr">{{ qrcode(url, 180, 4) }}</div>
<img src="{{ qrcode_png(url, 180, 4) }}" alt="Check-in QR">"#,
    )
    .unwrap();

    let app = Application::configure()
        .for_testing(&root)
        .with_providers(|providers| {
            providers.add(QrCodeServiceProvider);
        })
        .with_routing(|routing, _| {
            routing.routes(|routes| {
                routes.get("/badge", || async {
                    laravel::view::view(
                        "badge",
                        BTreeMap::from([("url", "https://example.test/check-in/café")]),
                    )
                });
            });
        })
        .create();

    let response = app.get("/badge").await;
    let _ = std::fs::remove_dir_all(&root);
    response
        .assert_ok()
        .assert_see_html("<svg ")
        .assert_see_html("data:image/png;base64,");
}

#[cfg(feature = "oxblade")]
#[test]
fn recipe_oxblade_component() {
    use laravel_rust_qrcode::blade;
    use oxblade::{engine::Environment, loader::MemoryLoader, value::ValueMap};

    let env = blade::register(Environment::builder(MemoryLoader::new())).build();
    let html = env
        .render_str(
            r##"<x-qrcode data="https://example.test/tickets/42" size="174" margin="4" error-correction="M" foreground="#123456" background="#f0f1f2" />"##,
            ValueMap::new(),
        )
        .unwrap();
    assert!(html.starts_with("<svg "));
}

#[test]
fn recipe_sepa_invoice_payment_qr() {
    let transfer = EpcSepa::new("Example Shop", "BE59000000012326")
        .amount_cents(1_234)
        .remittance_text("Invoice 1042");

    let png = Generator::new()
        .format(Format::Png)
        .size(300)
        .margin(4)
        .generate_sepa(&transfer)
        .unwrap();

    assert_eq!(png.content_type(), "image/png");
    assert!(png.as_bytes().starts_with(b"\x89PNG\r\n\x1a\n"));
}

#[cfg(feature = "sepa")]
#[test]
fn recipe_sepa_typed_iban_and_ogm() {
    use laravel_rust_qrcode::payload::{Iban, Ogm};

    let account = Iban::parse("BE59 0000 0001 2326").unwrap();
    let reference = Ogm::from_base("0000000123").unwrap();
    let transfer = EpcSepa::from_iban("Example Shop", &account)
        .amount_cents(1_234)
        .ogm_reference(&reference);

    let svg = Generator::new()
        .format(Format::Svg)
        .size(300)
        .margin(4)
        .generate_sepa(&transfer)
        .unwrap();

    assert!(svg.as_svg().is_some());
}

#[test]
fn recipe_branded_eps_and_structured_payloads() {
    let eps = Generator::new()
        .format(Format::Eps)
        .size(300)
        .margin(4)
        .error_correction(ErrorCorrection::High)
        .color(Color::rgb(15, 23, 42))
        .background_color(Color::rgba(255, 255, 255, 0))
        .generate("https://example.test/brochure")
        .unwrap();

    assert_eq!(eps.content_type(), "application/postscript");
    assert!(eps.as_bytes().starts_with(b"%!PS-Adobe-"));

    let mut btc_opts = BitcoinOptions::default();
    btc_opts.amount = Some("0.005");
    btc_opts.label = Some("Invoice 1042");

    let btc_uri = btc("bc1qexampleaddress", btc_opts).unwrap();
    let mail_uri = email(None, Some("Invoice 1042"), Some("Payment attached")).unwrap();
    let geo_uri = geo(51.0543, 3.7174).unwrap();
    assert!(mail_uri.contains("subject=Invoice+1042"));
    assert_eq!(geo_uri, "geo:51.0543,3.7174");

    let generator = Generator::new().encoding(Encoding::Utf8).size(200).margin(4);
    let data_uri = generator.png_data_uri(&btc_uri).unwrap();
    assert!(data_uri.starts_with("data:image/png;base64,"));
}

#[test]
fn recipe_custom_matrix_and_raw_bytes() {
    let matrix = Encoder::new()
        .error_correction(ErrorCorrection::Medium)
        .encode("HI")
        .unwrap();

    let mut lines = Vec::with_capacity(matrix.width());
    for y in 0..matrix.width() {
        let row: String = (0..matrix.width())
            .map(|x| {
                if matrix.is_dark(x, y) == Some(true) {
                    "##"
                } else {
                    "  "
                }
            })
            .collect();
        lines.push(row);
    }
    assert_eq!(lines.len(), matrix.width());

    let binary = Encoder::new().encode_bytes(&[0x00, 0xFF, 0x10, 0x20]).unwrap();
    assert_eq!(binary.mode(), Mode::Byte);
    assert_eq!(binary.eci(), None);
}
