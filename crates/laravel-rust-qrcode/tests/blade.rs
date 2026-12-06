//! Standalone Blade rendering and Laravel provider integration.

#![cfg(feature = "oxblade")]

use laravel_rust_qrcode::{Color, Encoding, ErrorCorrection, Generator, QrCodeServiceProvider, blade};
use oxblade::{
    engine::Environment,
    error::Result,
    loader::MemoryLoader,
    value::{Value, ValueMap},
};

fn render(template: &str, data: ValueMap<'_>) -> Result<String> {
    blade::register(Environment::builder(MemoryLoader::new()))
        .build()
        .render_str(template, data)
}

#[allow(clippy::unwrap_used)] // A failed reference render should fail the test.
fn svg(generator: Generator, text: &str) -> String {
    generator
        .encoding(Encoding::Utf8)
        .generate(text)
        .unwrap()
        .as_svg()
        .unwrap()
        .to_owned()
}

#[test]
fn helpers_render_utf8_svg_and_png_with_optional_dimensions() {
    let payload = "Café 東京";
    let generator = Generator::new().encoding(Encoding::Utf8).size(174).margin(4);
    let html = render(
        r#"<div>{{ qrcode(ticket_url, 174, 4) }}</div><img src="{{ qrcode_png(ticket_url, 174, 4) }}" alt="Ticket QR code">"#,
        ValueMap::from([("ticket_url".into(), Value::string(payload))]),
    )
    .unwrap();
    let png = generator.png_data_uri(payload).unwrap();
    assert!(png.starts_with("data:image/png;base64,"));
    assert_eq!(
        html,
        format!(
            "<div>{}</div><img src=\"{png}\" alt=\"Ticket QR code\">",
            svg(generator, payload),
        ),
    );
    assert_eq!(
        render("{{ qrcode('test') }}", ValueMap::new()).unwrap(),
        svg(Generator::new(), "test"),
    );
    assert_eq!(
        render(
            "{{ qrcode('test', missing_size, 4) }}",
            ValueMap::from([("missing_size".into(), Value::Null)]),
        )
        .unwrap(),
        svg(Generator::new().margin(4), "test"),
    );
    assert_eq!(
        render("{{ qrcode('test', 174.0, true) }}", ValueMap::new()).unwrap(),
        svg(Generator::new().size(174).margin(1), "test"),
    );
    assert_eq!(
        render("{{ qrcode_png('test', 174) }}", ValueMap::new()).unwrap(),
        Generator::new()
            .encoding(Encoding::Utf8)
            .size(174)
            .png_data_uri("test")
            .unwrap(),
    );
}

#[test]
fn helpers_reject_invalid_arity_types_and_qr_options() {
    for template in [
        "{{ qrcode() }}",
        "{{ qrcode('test', 100, 4, 1) }}",
        "{{ qrcode(42) }}",
        "{{ qrcode('test', -1) }}",
        "{{ qrcode('test', 174.5) }}",
        "{{ qrcode('test', '174') }}",
        "{{ qrcode('test', 100, 65) }}",
        "{{ qrcode('') }}",
        "{{ qrcode_png('test', 1) }}",
    ] {
        assert!(render(template, ValueMap::new()).is_err(), "{template}");
    }
}

#[test]
fn component_renders_literal_and_bound_props() {
    assert_eq!(
        render(r#"<x-qrcode value="Café 東京" />"#, ValueMap::new()).unwrap(),
        svg(Generator::new(), "Café 東京"),
    );
    let html = render(
        r##"<x-qrcode :data="ticket_url" size="174" :margin="quiet_zone" error-correction="M" foreground="#123456" background="#F0F1F2" />"##,
        ValueMap::from([
            ("ticket_url".into(), Value::string("Café 東京")),
            ("quiet_zone".into(), Value::Int(4)),
        ]),
    )
    .unwrap();
    assert_eq!(
        html,
        svg(
            Generator::new()
                .size(174)
                .margin(4)
                .error_correction(ErrorCorrection::Medium)
                .color(Color::rgb(0x12, 0x34, 0x56))
                .background_color(Color::rgb(0xf0, 0xf1, 0xf2)),
            "Café 東京",
        ),
    );
}

#[test]
fn component_rejects_missing_conflicting_or_invalid_props() {
    for template in [
        r#"<x-qrcode />"#,
        r#"<x-qrcode data="one" value="two" />"#,
        r#"<x-qrcode data="" />"#,
        r#"<x-qrcode :data="123" />"#,
        r#"<x-qrcode data="test" size="no" />"#,
        r#"<x-qrcode data="test" size="0" />"#,
        r#"<x-qrcode data="test" :size="-1" />"#,
        r#"<x-qrcode data="test" :margin="1.5" />"#,
        r#"<x-qrcode data="test" margin="65" />"#,
        r#"<x-qrcode data="test" error-correction="X" />"#,
        r#"<x-qrcode data="test" background="red" />"#,
    ] {
        assert!(render(template, ValueMap::new()).is_err(), "{template}");
    }
}

#[test]
fn text_and_html_marked_values_are_encoded_not_interpolated() {
    let payload = r#""><script>alert(1)</script><svg onload="alert(1)">"#;
    let expected = svg(Generator::new(), payload);
    for value in [Value::string(payload), Value::html(payload)] {
        let data = ValueMap::from([("payload".into(), value)]);
        assert_eq!(render("{{ qrcode(payload) }}", data.clone()).unwrap(), expected,);
        assert_eq!(
            render(
                r#"<x-qrcode :data="payload" :aria-label="payload" :onload="payload" />"#,
                data,
            )
            .unwrap(),
            expected,
        );
    }
}

#[test]
fn component_rejects_attribute_injection_in_options() {
    let payload = r##"#123456" onload="alert(1)" style="fill:url(javascript:alert(1))"##;
    for prop in ["foreground", "background", "error-correction", "size", "margin"] {
        let template = format!(r#"<x-qrcode data="test" :{prop}="payload" />"#);
        for value in [Value::string(payload), Value::html(payload)] {
            let data = ValueMap::from([("payload".into(), value)]);
            assert!(render(&template, data).is_err(), "{prop}");
        }
    }
}

#[tokio::test]
async fn laravel_registers_both_helpers_and_component_on_boot() {
    use laravel::{Application, view::view};
    use oxblade_laravel::{BladeEngine, BladeServiceProvider};

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let app = Application::configure()
        .for_testing(root)
        .with_providers(|providers| {
            providers.add(BladeServiceProvider::new(|_| BladeEngine::new()));
            providers.add(QrCodeServiceProvider);
        })
        .create();
    app.boot().await.unwrap();
    let html = app
        .scope(async || {
            view(
                "qrcode-blade",
                std::collections::BTreeMap::from([("ticket_url", "Café 東京")]),
            )
            .render()
            .unwrap()
            .into_string()
        })
        .await;
    assert_eq!(html.matches("<svg xmlns=").count(), 2, "{html}");
    assert!(html.contains("width=\"174\""), "{html}");
    assert!(html.contains("src=\"data:image/png;base64,"), "{html}");
    assert!(html.contains("fill=\"#123456\""), "{html}");
}
