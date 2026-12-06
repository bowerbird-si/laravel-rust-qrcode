# laravel-rust-qrcode

Generate SVG, PNG and EPS QR codes for Rust and Laravel for Rust routes, MiniJinja and Blade views, and files.

Checked against 83 fixtures from [simplesoftwareio/simple-qrcode](https://github.com/SimpleSoftwareIO/simple-qrcode) 4.2.0, PNG rendering runs in pure Rust with no Imagick dependency. Use `laravel-rust-qrcode` in Laravel for Rust apps or depend directly on `laravel-rust-qrcode-core` when you need framework-free encoding, rendering and payload builders.

## Start

| If you want to… | Read |
| --- | --- |
| Install the crate, render your first PNG or SVG and wire `QrCodeServiceProvider` | [Getting started](getting-started.md) |

## Guides

| If you want to… | Read |
| --- | --- |
| Configure encodings, error correction, fixed version/mask, colors, PNG sizing and custom matrix renderers | [Encoding and rendering](encoding-and-rendering.md) |
| Build QR payloads for Wi-Fi, email, SMS, phone calls, coordinates, Bitcoin and SEPA payments | [Payloads](payloads.md) |

## Cookbook

| If you want to… | Read |
| --- | --- |
| Copy tested recipes for Wi-Fi cards, Laravel PNG routes, MiniJinja views, EPS print output and custom renderers | [Cookbook](cookbook.md) |

## Reference

| If you want to… | Read |
| --- | --- |
| Look up every encoder, renderer and payload error variant and fix common issues | [Troubleshooting](troubleshooting.md) |
| Understand template output and what SEPA validation covers | [QR code output and payment data](security.md) |
| See how encoding, matrices and renderers are checked against Simple QrCode 4.2.0 | [PHP parity](parity.md) |

## Migrating

| If you want to… | Read |
| --- | --- |
| Map PHP Simple QrCode facade calls and helpers to Rust | [Migrating from PHP](migrating-from-php.md) |

Community package, not affiliated with Laravel.
