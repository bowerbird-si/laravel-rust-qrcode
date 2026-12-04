//! Generate a PNG QR code with a four-module quiet zone.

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
