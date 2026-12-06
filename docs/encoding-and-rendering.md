# Encoding and rendering

Configure QR encodings, error correction levels, fixed version or mask selection, opaque or translucent colors, SVG/PNG/EPS output and custom matrix renderers.

All encoder and renderer types live in `laravel_rust_qrcode_core` and are reexported from `laravel_rust_qrcode`.

> **Current scope (0.1.0):** SVG, PNG and EPS rendering with solid foreground and background colors are implemented. Module styles (dots/rounded), custom finder eyes, gradients and merged PNG logos are planned and not yet part of the 0.1.0 API.

## Configure `Generator`, `Encoder` and `Renderer`

For normal output, chain builder methods on `Generator::new()`:

```rust
use laravel_rust_qrcode::{Color, Encoding, ErrorCorrection, Format, Generator};

let code = Generator::new()
    .format(Format::Png)
    .size(240)
    .margin(4)
    .encoding(Encoding::Utf8)
    .error_correction(ErrorCorrection::High)
    .color(Color::rgb(17, 24, 39))
    .background_color(Color::rgb(255, 255, 255))
    .generate("Café résumé")?;
```

When you need fixed version/mask selection or want to inspect the module matrix before drawing, build an explicit `Encoder` and `Renderer` (or pass them to `Generator::new().with_encoder(enc).with_renderer(ren)`):

```rust
use laravel_rust_qrcode::{Encoder, ErrorCorrection, Format, Renderer};

let matrix = Encoder::new()
    .error_correction(ErrorCorrection::Quartile)
    .version(5)
    .mask(2)
    .encode("ORDER-2026-1042")?;

let code = Renderer::new()
    .format(Format::Svg)
    .size(200)
    .margin(4)
    .render(&matrix)?;
```

## Text encodings and raw binary bytes

`Generator` and `Encoder` default to ISO-8859-1 (`Encoding::Latin1`) to match PHP Simple QrCode. Switch to `.encoding(Encoding::Utf8)` whenever text includes characters outside Latin-1 (note that the MiniJinja template helpers `qrcode` and `qrcode_png` always use UTF-8).

- **Supported encodings:** `Encoding` variants `Utf8`, `Utf16Be`, `Ascii`, `Latin1`, `Iso8859_2` through `Iso8859_11`, `Iso8859_13` through `Iso8859_16`, `ShiftJis`, `Windows1250`, `Windows1251`, `Windows1252`, `Windows1256`, `Gbk` and `EucKr`. `FromStr` parses their standard labels case-insensitively (`"UTF-8"`, `"ISO-8859-1"` through `"ISO-8859-16"` excluding 12, `"SHIFT-JIS"`, `"SHIFT_JIS"`, `"ASCII"`, `"US-ASCII"`, `"WINDOWS-1250"`, `"WINDOWS-1251"`, `"WINDOWS-1252"`, `"WINDOWS-1256"`, `"UTF-16BE"`, `"GBK"`, `"EUC-KR"`).
- **Automatic mode selection:** `ShiftJis` tries QR Kanji mode before byte mode with ECI 20. Other encodings try numeric or alphanumeric mode before transcoding into byte mode.
- **Raw bytes:** call `Generator::generate_bytes(&[u8])` or `Encoder::encode_bytes(&[u8])` to encode opaque binary data in byte mode without ECI, ignoring any configured text `Encoding`.
- **Preflight caps:** source text is capped at `7089 * 4` bytes and raw byte input at `2953` bytes before version/capacity checks (`EncodeError::TooLong`).

## Formats, colors and PNG sizing rules

| Setting | Valid range | Default |
| --- | --- | --- |
| `format` | `Format::Svg` (`image/svg+xml`), `Format::Png` (`image/png`), `Format::Eps` (`application/postscript`) | `Format::Svg` |
| `size` | `1..=4096` pixels or PostScript points | `100` |
| `margin` | `0..=64` modules on each side | `0` |
| `error_correction` | `Low` (`L`), `Medium` (`M`), `Quartile` (`Q`), `High` (`H`) | `Low` |
| `version` (on `Encoder`) | `1..=40` | automatic |
| `mask` (on `Encoder`) | `0..=7` | automatic |
| `color` / `background_color` | `Color::rgb(r, g, b)` or `Color::rgba(r, g, b, a)` (`0..=255` alpha) | `Color::BLACK` on `Color::WHITE` |

- **PNG minimum edge:** PNG rendering requires at least one pixel per module including both quiet-zone margins:
  `size >= matrix.width() + 2 * margin` (equivalently `17 + 4 * version + 2 * margin`).
  Smaller canvases return `RenderError::RasterTooSmall`. Pick a multiple of `matrix.width() + 2 * margin` when you want uniform integer module widths.
- **Alpha handling:** SVG and PNG support full 0–255 alpha. EPS has no partial transparency, so translucent foreground/background colors are composited onto white, and a background with alpha `0` skips emitting a background fill.
- **Data URI helper:** `Generator::png_data_uri(text)` returns a `data:image/png;base64,...` string directly.

## Inspect the module matrix for custom renderers

`Encoder::encode` and `Encoder::encode_bytes` (or `QrCode::encode` with defaults) return a read-only `QrCode` you can draw onto any target (terminal ANSI art, PDF, canvas, custom SVG):

| Method | Returns |
| --- | --- |
| `qr.width()` | Side length in modules (excluding quiet zone) |
| `qr.version()` | Selected QR version (`1..=40`) |
| `qr.mask()` | Selected mask pattern (`0..=7`) |
| `qr.error_correction()` | Applied `ErrorCorrection` level |
| `qr.mode()` | `Mode::{Numeric, Alphanumeric, Byte, Kanji}` |
| `qr.eci()` | Optional ECI designator (`Option<u8>`) |
| `qr.is_dark(x, y)` | `Option<bool>` (`None` outside `0..qr.width()`) |

## Next steps

- Build structured Wi-Fi, email, SMS, phone, geo and Bitcoin strings in [Payloads](payloads.md).
- Copy tested rendering and custom-matrix examples from the [Cookbook](cookbook.md).
- Look up exact `EncodeError` and `RenderError` variants in [Troubleshooting](troubleshooting.md).
