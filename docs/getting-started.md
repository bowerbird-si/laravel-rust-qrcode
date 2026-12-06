# Getting started

Install `laravel-rust-qrcode` (or standalone `laravel-rust-qrcode-core`), render your first PNG or SVG QR code and register Laravel routes and MiniJinja template helpers.

## Choose a crate and features

Add `laravel-rust-qrcode` to a Laravel for Rust project:

```toml
[dependencies]
laravel-rust-qrcode = "0.1.0"
```

The `minijinja` feature is enabled by default and installs the `qrcode` and `qrcode_png` template helpers. If your app does not render MiniJinja views, disable default features without losing `Generator`, `QrCodeFactory` or HTTP responses:

```toml
[dependencies]
laravel-rust-qrcode = { version = "0.1.0", default-features = false }
```

For use outside Laravel, depend directly on `laravel-rust-qrcode-core = "0.1.0"` for `Encoder`, `Renderer`, `QrCode` and `payload`.

## Render your first QR code

```rust
use laravel_rust_qrcode::{Format, Generator};

fn main() -> Result<(), laravel_rust_qrcode::Error> {
    let code = Generator::new()
        .format(Format::Png)
        .size(174)
        .margin(4)
        .generate("https://example.test/")?;

    println!("{} ({} bytes)", code.content_type(), code.as_bytes().len());
    Ok(())
}
```

Use `code.as_bytes()` to borrow the output, `code.into_bytes()` to take ownership, `code.as_svg()` for SVG text (`None` for PNG/EPS), or `Generator::write_to(text, path)?` to render directly to a file (`code.write_to(path)` returns `std::io::Result<()>`).

A `Generator` can be reused across multiple `.generate(...)` calls. Its defaults match PHP Simple QrCode: SVG output, 100-pixel canvas, zero margin, opaque black on white, error correction `Low` and ISO-8859-1 (`Latin1`). Always set a margin of at least `4` modules for reliable scanning.

## Register the Laravel service provider

Register `QrCodeServiceProvider` explicitly in `Application::configure().with_providers(...)`:

```rust
use laravel::Application;
use laravel_rust_qrcode::QrCodeServiceProvider;

let app = Application::configure()
    .with_providers(|providers| {
        providers.add(QrCodeServiceProvider);
    })
    .create();
```

Inject the stateless `QrCodeFactory` in a route handler and call `.builder()` for a fresh `Generator` per request:

```rust
use laravel::{container::Inject, http::Response};
use laravel_rust_qrcode::{Format, QrCodeFactory};

async fn ticket_code(qr: Inject<QrCodeFactory>) -> laravel::Result<Response> {
    Ok(qr
        .builder()
        .format(Format::Png)
        .size(174)
        .margin(4)
        .response("https://example.test/tickets/42")?)
}
```

`Generator::response(...)` (or `image_response(rendered)`) returns an HTTP 200 response with the matching `Content-Type` header (`image/svg+xml`, `image/png` or `application/postscript`).

## Render inside MiniJinja views

With the default `minijinja` feature enabled, `QrCodeServiceProvider` (or standalone `add_template_functions`) registers two view helpers that accept `(text, size?, margin?)` and encode text as **UTF-8**:

```html
<div>{{ qrcode(ticket_url, 174, 4) }}</div>
<img src="{{ qrcode_png(ticket_url, 174, 4) }}" alt="Ticket QR code">
```

`qrcode(...)` emits safe generated SVG markup and `qrcode_png(...)` returns a `data:image/png;base64,...` URI. For email attachments, render PNG bytes in Rust and attach `code.into_bytes()` as `image/png`.

## Next steps

- Learn all encoding, sizing, color, EPS and custom-matrix APIs in [Encoding and rendering](encoding-and-rendering.md).
- Build structured Wi-Fi, email, SMS, phone, geo and Bitcoin QR codes in [Payloads](payloads.md).
- Copy complete tested examples from the [Cookbook](cookbook.md).
- Look up error variants and PNG sizing rules in [Troubleshooting](troubleshooting.md).
