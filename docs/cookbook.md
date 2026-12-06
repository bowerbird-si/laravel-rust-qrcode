# Cookbook

Tested Rust recipes for Wi-Fi cards, SEPA invoices, Laravel PNG routes, MiniJinja and oxblade views, EPS, and custom matrices.

Runnable versions of these recipes are compiled and verified in `crates/laravel-rust-qrcode/tests/cookbook.rs`.

## Guest Wi-Fi card as SVG and PNG

Build an escaped WPA Wi-Fi payload and render it both as an inline SVG and as a scannable PNG with a four-module quiet zone.

```rust
use laravel_rust_qrcode::{
    Encoding, ErrorCorrection, Format, Generator,
    payload::{Wifi, WifiSecurity},
};

let payload = Wifi::new("Office;Guest")
    .security(WifiSecurity::Wpa, Some("coffee:2026"))
    .hidden(false)
    .payload();

let base = Generator::new()
    .encoding(Encoding::Utf8)
    .error_correction(ErrorCorrection::Medium)
    .margin(4);

let svg = base.clone().format(Format::Svg).size(240).generate(&payload)?;
let png = base.format(Format::Png).size(240).generate(&payload)?;

assert!(svg.as_svg().is_some());
assert_eq!(png.content_type(), "image/png");
```

Setting `.encoding(Encoding::Utf8)` encodes non-ASCII network names or passphrases without hitting `EncodingError::Unrepresentable`.

## Serve a PNG QR code from a Laravel for Rust route

Register `QrCodeServiceProvider`, inject `QrCodeFactory` into a route handler and return `Generator::response(...)` with `image/png`.

```rust
use laravel::{Application, container::Inject, http::Response};
use laravel_rust_qrcode::{Format, QrCodeFactory, QrCodeServiceProvider};

async fn ticket_qr(qr: Inject<QrCodeFactory>) -> laravel::Result<Response> {
    Ok(qr
        .builder()
        .format(Format::Png)
        .size(200)
        .margin(4)
        .response("https://example.test/tickets/42")?)
}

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
```

`QrCodeFactory::builder()` returns a fresh `Generator` on every call, so options configured in one route never leak into another.

## Embed inline SVG and PNG data URIs in MiniJinja templates

Register `QrCodeServiceProvider` (with the default `minijinja` feature enabled) or call `add_template_functions(&mut view_config)` on your app's `ViewConfig` to register `qrcode` and `qrcode_png`:

```html
<!-- resources/views/badge.html -->
<div class="qr">{{ qrcode(url, 180, 4) }}</div>
<img src="{{ qrcode_png(url, 180, 4) }}" alt="Check-in QR">
```

```rust
use std::collections::BTreeMap;
use laravel::Application;
use laravel_rust_qrcode::QrCodeServiceProvider;

let app = Application::configure()
    .for_testing(root)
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
```

Both helpers encode text as UTF-8 regardless of `Generator`'s Latin-1 default, and `qrcode(...)` marks its generated SVG output safe so MiniJinja does not escape the tags.

## Render `<x-qrcode />` and helpers in oxblade templates

With the optional `oxblade` feature enabled, call `blade::register(builder)` on a standalone Oxblade environment (or add `BladeServiceProvider` and `QrCodeServiceProvider` together in Laravel) to use `qrcode()`, `qrcode_png()`, and `<x-qrcode />`:

```rust
use laravel_rust_qrcode::blade;
use oxblade::{engine::Environment, loader::MemoryLoader, value::ValueMap};

let env = blade::register(Environment::builder(MemoryLoader::new())).build();
let html = env.render_str(
    r##"<x-qrcode data="https://example.test/tickets/42" size="174" margin="4" error-correction="M" foreground="#123456" background="#f0f1f2" />"##,
    ValueMap::new(),
)?;
assert!(html.starts_with("<svg "));
```

`<x-qrcode />` encodes payloads as UTF-8, validates `#RRGGBB` colors and error-correction levels (`L`, `M`, `Q`, `H`), and does not forward arbitrary extra attributes into the rendered SVG.

## SEPA invoice payment QR code (EPC069-12)

Build an EPC069-12 version `002` euro credit transfer QR code for an invoice with `EpcSepa` and `Generator::generate_sepa`. The helper always encodes raw UTF-8 bytes at error-correction level `Medium` while keeping the generator's format, size, margin, and colors:

```rust
use laravel_rust_qrcode::{Format, Generator, payload::EpcSepa};

let transfer = EpcSepa::new("Example Shop", "BE59000000012326")
    .amount_cents(1_234)
    .remittance_text("Invoice 1042");

let png = Generator::new()
    .format(Format::Png)
    .size(300)
    .margin(4)
    .generate_sepa(&transfer)?;

assert_eq!(png.content_type(), "image/png");
```

With the `sepa` Cargo feature enabled, pass parsed `Iban` and Belgian `Ogm` references directly instead of formatting strings manually:

```rust
use laravel_rust_qrcode::{
    Format, Generator,
    payload::{EpcSepa, Iban, Ogm},
};

let account = Iban::parse("BE59 0000 0001 2326")?;
let reference = Ogm::from_base("0000000123")?;
let transfer = EpcSepa::from_iban("Example Shop", &account)
    .amount_cents(1_234)
    .ogm_reference(&reference);

let svg = Generator::new()
    .format(Format::Svg)
    .size(300)
    .margin(4)
    .generate_sepa(&transfer)?;

assert!(svg.as_svg().is_some());
```

Use `structured_reference` instead of `remittance_text` (or `ogm_reference`) for an already validated creditor reference such as ISO 11649 RF; setting both remittance fields returns `PayloadError::SepaRemittanceConflict`.

## Branded colors and print-ready EPS output

Configure custom foreground/background colors with `Color::rgb` or `Color::rgba` and generate high-correction EPS for print layouts.

```rust
use laravel_rust_qrcode::{Color, ErrorCorrection, Format, Generator};

let eps = Generator::new()
    .format(Format::Eps)
    .size(300)
    .margin(4)
    .error_correction(ErrorCorrection::High)
    .color(Color::rgb(15, 23, 42))
    .background_color(Color::rgba(255, 255, 255, 0))
    .generate("https://example.test/brochure")?;

assert_eq!(eps.content_type(), "application/postscript");
assert!(eps.as_bytes().starts_with(b"%!PS-Adobe-"));
```

In EPS output, a background alpha of `0` omits the background fill rectangle so the vector QR code sits over colored print artwork, while partially translucent foreground colors composite onto white.

## Payment, email and geographic location payloads

Build validated Bitcoin, email and geo payloads and generate PNG data URIs for web or invoice templates.

```rust
use laravel_rust_qrcode::{
    Encoding, Generator,
    payload::{BitcoinOptions, btc, email, geo},
};

let mut btc_opts = BitcoinOptions::default();
btc_opts.amount = Some("0.005");
btc_opts.label = Some("Invoice 1042");

let btc_uri = btc("bc1qexampleaddress", btc_opts)?;
let mail_uri = email(None, Some("Invoice 1042"), Some("Payment attached"))?;
let geo_uri = geo(51.0543, 3.7174)?;

let generator = Generator::new().encoding(Encoding::Utf8).size(200).margin(4);
let btc_qr = generator.png_data_uri(&btc_uri)?;
let mail_qr = generator.png_data_uri(&mail_uri)?;
let geo_qr = generator.png_data_uri(&geo_uri)?;
assert!(btc_qr.starts_with("data:image/png;base64,"));
assert!(mail_qr.starts_with("data:image/png;base64,"));
assert!(geo_qr.starts_with("data:image/png;base64,"));
```

## Custom ASCII renderer and raw binary encoding

Use `Encoder` directly to inspect `QrCode::is_dark(x, y)` for custom output targets, or call `encode_bytes` for opaque binary payloads without ECI.

```rust
use laravel_rust_qrcode::{Encoder, ErrorCorrection, Mode};

let matrix = Encoder::new()
    .error_correction(ErrorCorrection::Medium)
    .encode("HI")?;

let mut lines = Vec::with_capacity(matrix.width());
for y in 0..matrix.width() {
    let row: String = (0..matrix.width())
        .map(|x| if matrix.is_dark(x, y) == Some(true) { "##" } else { "  " })
        .collect();
    lines.push(row);
}
assert_eq!(lines.len(), matrix.width());

let binary = Encoder::new().encode_bytes(&[0x00, 0xFF, 0x10, 0x20])?;
assert_eq!(binary.mode(), Mode::Byte);
assert_eq!(binary.eci(), None);
```

## Next steps

- Review all encoding, sizing and color bounds in [Encoding and rendering](encoding-and-rendering.md).
- Diagnose encoder, renderer and payload errors in [Troubleshooting](troubleshooting.md).
