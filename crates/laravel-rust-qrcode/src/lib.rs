//! Generate SVG, PNG and EPS QR codes in Laravel for Rust.
//!
//! A port of [simplesoftwareio/simple-qrcode](https://github.com/SimpleSoftwareIO/simple-qrcode) to Laravel for Rust.
//!
//! ```
//! assert_eq!(laravel_rust_qrcode::version(), env!("CARGO_PKG_VERSION"));
//! ```
#![forbid(unsafe_code)]
#![deny(missing_docs)]

/// The version of this crate.
///
/// ```
/// assert!(!laravel_rust_qrcode::version().is_empty());
/// ```
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_set() {
        assert_eq!(super::version(), env!("CARGO_PKG_VERSION"));
    }
}
