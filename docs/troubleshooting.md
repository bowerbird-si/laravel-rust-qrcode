# Troubleshooting

Look up every error type in `laravel-rust-qrcode` and `laravel-rust-qrcode-core` and solve common sizing, character-encoding, MiniJinja and payload issues.

## Error reference

### Top-level adapter error (`laravel_rust_qrcode::Error`)

| Variant | Cause |
| --- | --- |
| `Error::Encode(EncodeError)` | Encoding failed (empty text, unsupported characters, capacity exceeded, invalid version/mask) or a SEPA payload failed validation |
| `Error::Render(RenderError)` | Rendering failed (dimensions out of range, PNG canvas too small, PNG encoder failure) |
| `Error::Io(std::io::Error)` | `write_to(path)` could not create or write the file |

### Core error types

| Type & variant | When it happens | Fix |
| --- | --- | --- |
| `EncodeError::Empty` | Empty text or empty byte slice | Validate input is nonempty before calling `generate` / `encode` |
| `EncodeError::Encoding(EncodingError::Unrepresentable(enc))` | Text contains characters outside the selected `Encoding` (often default `Latin1`) | Set `.encoding(Encoding::Utf8)` |
| `EncodeError::Payload(PayloadError)` | An EPC069-12 transfer failed validation | Inspect the wrapped error and correct the transfer field |
| `EncodeError::TooLong` | Data exceeds QR capacity at the chosen error-correction level/version, or exceeds preflight caps (`7089 * 4` text bytes / `2953` raw bytes) | Shorten payload, lower `ErrorCorrection`, or remove a tight fixed `.version(...)` |
| `EncodeError::InvalidVersion` | Fixed version outside `1..=40` | Pass `1..=40` or let `Encoder` choose automatically |
| `EncodeError::InvalidMask` | Fixed mask outside `0..=7` | Pass `0..=7` or let `Encoder` choose automatically |
| `RenderError::Dimensions` | Canvas size outside `1..=4096`, or margin above `64` | Keep `size` in `1..=4096` and `margin` in `0..=64` |
| `RenderError::RasterTooSmall` | PNG `size` is smaller than `matrix.width() + 2 * margin` | Increase `size` to at least `17 + 4 * version + 2 * margin` |
| `RenderError::Png` | Underlying PNG encoding failure | Inspect the wrapped error details |
| `PayloadError::Email` | Invalid mailbox format in `payload::email` | Pass a plain ASCII mailbox with a dotted domain (no display name or domain literal) |
| `PayloadError::Coordinates` | Non-finite or out-of-range latitude (`±90`) / longitude (`±180`) | Validate coordinates before calling `payload::geo` |
| `PayloadError::BitcoinAmount` | Non-decimal `amount` string in `payload::btc` | Pass digits with an optional nonempty fractional part such as `"0.001"` |
| `PayloadError::SepaBic` | Provided BIC is not 8 or 11 ASCII letters or digits | Check the bank identifier |
| `PayloadError::SepaBeneficiary` | Payee name is blank, contains controls or line separators, or exceeds 70 characters | Supply a single-line name |
| `PayloadError::SepaIban` | IBAN is not uppercase electronic form or fails the checksum | Verify the IBAN and remove spaces, or use the typed IBAN constructor |
| `PayloadError::SepaAmount` | Amount is outside 1 through 99,999,999,999 cents | Provide the exact amount in cents or leave it unset |
| `PayloadError::SepaPurpose` | Purpose code is longer than four characters or has a non-ASCII-alphanumeric character | Supply a valid purpose code or omit it |
| `PayloadError::SepaRemittanceConflict` | Both structured and unstructured remittance are set | Set only one field |
| `PayloadError::SepaStructuredReference`, `SepaRemittanceText`, `SepaInformation` | Optional text has a control character or line separator, or exceeds its field's character limit | Check the field against the [SEPA payload guide](payloads.md#sepa-payment-requests) |
| `PayloadError::SepaTooLong` | Transfer payload exceeds 331 UTF-8 bytes | Shorten optional fields. Non-ASCII characters can take more than one byte |
| `EncodingError::Unsupported(label)` | Unrecognized name passed to `str::parse::<Encoding>()` | Use a supported name such as `"UTF-8"`, `"ISO-8859-1"` or `"SHIFT-JIS"` |
| `FormatParseError` / `ErrorCorrectionParseError` | Invalid string passed to `Format::from_str` or `ErrorCorrection::from_str` | Use `"svg"`/`"png"`/`"eps"` and `"L"`/`"M"`/`"Q"`/`"H"` |

## Common symptoms and fixes

### Non-ASCII text (such as `é`, `€` or Japanese) fails with `Unrepresentable`

- **Cause:** `Generator` and `Encoder` default to `Encoding::Latin1` (ISO-8859-1) to match PHP Simple QrCode, which cannot represent characters such as `€`, emoji or CJK text.
- **Fix:** Call `.encoding(Encoding::Utf8)` on `Generator` or `Encoder`. (MiniJinja's `qrcode` and `qrcode_png` helpers already use UTF-8.)

### PNG rendering fails with `RenderError::RasterTooSmall` on longer URLs

- **Cause:** Longer payloads pick a higher QR version with more modules. PNG needs at least 1 pixel per module including both quiet-zone sides (`size >= matrix.width() + 2 * margin`). For example, a version 10 symbol (`57` modules) with margin `4` requires at least `65` pixels; a version 25 symbol (`117` modules) with margin `4` requires at least `125` pixels, so the default `100`-pixel canvas fails.
- **Fix:** Set an explicit `.size(240)` (or larger) on PNG generators, especially when encoding long URLs or Wi-Fi payloads with `ErrorCorrection::High`.

### MiniJinja template fails with `InvalidOperation`

- **Cause:** `qrcode(...)` and `qrcode_png(...)` wrap encoding/rendering errors (empty text, oversized margin, PNG canvas too small) into MiniJinja `InvalidOperation` errors.
- **Fix:** Ensure the template value is nonempty and pass an explicit `size` large enough for the payload and `margin` (for example `{{ qrcode_png(url, 240, 4) }}`).

### `<x-qrcode />` fails with a Blade render error

- **Cause:** `<x-qrcode />` requires a nonempty `data` or `value` prop, validates `size` (`1..=4096`), `margin` (`0..=64`), `error-correction` (`L`, `M`, `Q`, `H`), and `#RRGGBB` hex colors (`foreground` / `background`), and wraps QR generation errors into Blade render errors. Extra attributes are not forwarded to the rendered `<svg>`.
- **Fix:** Pass a nonempty string to `data` (or `value`), use 6-digit `#RRGGBB` colors, and wrap the component in a container element if you need custom HTML classes or wrapper attributes.

### Looking for gradients, rounded dots, custom eyes or logo overlays

- **Cause:** Module styles, finder eye styling, gradients and merged PNG logos are planned for a future release and are not yet implemented in the current release.
- **Fix:** Check [PHP parity](parity.md) for the current coverage matrix, or render a custom SVG/image from the raw `QrCode` matrix via `Encoder::encode` and `qr.is_dark(x, y)`.

### Compiling without MiniJinja pulls in unused template dependencies

- **Cause:** The `minijinja` feature is on by default in `laravel-rust-qrcode`.
- **Fix:** Set `default-features = false` on `laravel-rust-qrcode`, or depend directly on `laravel-rust-qrcode-core` when you do not need Laravel integration.

## Next steps

- Review all encoding and rendering bounds in [Encoding and rendering](encoding-and-rendering.md).
- Compare PHP Simple QrCode differences in [Migrating from PHP](migrating-from-php.md).
