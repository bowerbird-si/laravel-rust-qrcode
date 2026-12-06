# Payloads

Build QR payload strings for Wi-Fi networks, email drafts, geographic coordinates, phone calls, SMS messages and Bitcoin URIs, then pass the result to `Generator` or `Encoder`.

All six helpers live under `laravel_rust_qrcode::payload` (and `laravel_rust_qrcode_core::payload`). Each helper produces a `String` (or `Result<String, PayloadError>`) that you render with any format (`Svg`, `Png` or `Eps`).

## Payload helpers at a glance

| Helper | Signature | Validation |
| --- | --- | --- |
| `payload::email` | `(Option<&str>, Option<&str>, Option<&str>) -> Result<String, PayloadError>` | Checks optional ASCII mailbox with a dotted domain and no display name or domain literal (`PayloadError::Email`) |
| `payload::geo` | `(f64, f64) -> Result<String, PayloadError>` | Checks finite latitude in `-90.0..=90.0` and longitude in `-180.0..=180.0` (`PayloadError::Coordinates`) |
| `payload::phone_number` | `(&str) -> String` | Verbatim after `tel:`; validate untrusted numbers first |
| `payload::sms` | `(Option<&str>, Option<&str>) -> String` | Recipient inserted verbatim; body query percent-escaped; validate untrusted recipients first |
| `payload::Wifi` | `Wifi::new(ssid).security(...).hidden(...).payload() -> String` | Escapes `\`, `;`, `,`, `:` and `"`; does not validate SSID/password contents |
| `payload::btc` | `(&str, BitcoinOptions<'_>) -> Result<String, PayloadError>` | Checks decimal digits with optional nonempty fraction (`PayloadError::BitcoinAmount`); inserts `address` verbatim |

## Wi-Fi credentials

Use `payload::Wifi` with `WifiSecurity::{Open, Wpa, Wep}`:

```rust
use laravel_rust_qrcode::payload::{Wifi, WifiSecurity};

let text = Wifi::new("Studio;Guest")
    .security(WifiSecurity::Wpa, Some("pass:word"))
    .hidden(true)
    .payload();

assert_eq!(text, r"WIFI:T:WPA;S:Studio\;Guest;P:pass\:word;H:true;;");
```

- `WifiSecurity::Open` emits `T:nopass`.
- Use `.with_network_fields(security, password)` when you need to supply a security type or password independently.
- Delimiters (`\`, `;`, `,`, `:`, `"`) are backslash-escaped automatically, booleans are spelled `true`/`false`, and the payload terminates with `;;`.

## Email, geo, phone and SMS

```rust
use laravel_rust_qrcode::payload;

let mail = payload::email(
    None,
    Some("Ticket 42"),
    Some("Hello from Rust"),
)?;
let location = payload::geo(51.0543, 3.7174)?;
let call = payload::phone_number("+32470123456");
let text_msg = payload::sms(Some("+32470123456"), Some("See you at 8"));
```

- `email` percent-encodes reserved characters in the recipient and uses PHP-style form encoding for query parameters.
- `geo` formats plain decimal coordinates and rejects `NaN`, infinities or out-of-range values with `PayloadError::Coordinates`.
- `phone_number` and `sms` do **not** validate phone numbers; validate untrusted numbers first (for example with [laravel-rust-phone](https://oss.bowerbird.si/phone/)).

## Bitcoin payment URIs

`BitcoinOptions` is `#[non_exhaustive]`, so initialize it with `BitcoinOptions::default()` and set the fields you need:

```rust
use laravel_rust_qrcode::payload::{BitcoinOptions, btc};

let mut opts = BitcoinOptions::default();
opts.amount = Some("0.0025");
opts.label = Some("Coffee");
opts.message = Some("Invoice 1042");
opts.return_address = Some("https://example.test/paid");

let uri = btc("bc1qexampleaddress", opts)?;
```

- Pass `amount` as a decimal string (`"0.0025"`, not a float) to avoid floating-point rounding. Digits with an optional nonempty fractional part are accepted with no eight-decimal cap; invalid strings return `PayloadError::BitcoinAmount`.
- When all optional fields are `None`, `btc` omits the `?` query separator.
- `btc` inserts `address` verbatim without checking checksums or characters. Validate untrusted addresses in your application before generating payment QR codes.

## Next steps

- Render any of these payloads in SVG, PNG or EPS in the [Cookbook](cookbook.md).
- Check `Encoding` and sizing limits in [Encoding and rendering](encoding-and-rendering.md).
- Review `PayloadError` handling in [Troubleshooting](troubleshooting.md).
