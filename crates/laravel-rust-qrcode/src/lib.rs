//! Generate QR codes for Laravel routes, views and attachments.
//!
//! ```
//! use laravel_rust_qrcode::{Format, Generator};
//!
//! let image = Generator::new().format(Format::Png).size(174).margin(4).generate("https://example.test/")?;
//! assert_eq!(image.content_type(), "image/png");
//! # Ok::<(), laravel_rust_qrcode::Error>(())
//! ```

#![forbid(unsafe_code)]
#![deny(missing_docs)]

use std::{fmt, io, path::Path};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use laravel::http::{IntoResponse, Response};

pub use laravel_rust_qrcode_core::{
    Color, EncodeError, Encoder, Encoding, EncodingError, ErrorCorrection, ErrorCorrectionParseError, Format,
    FormatParseError, Mode, QrCode, RenderError, RenderedCode, Renderer, payload,
};

#[cfg(feature = "oxblade")]
pub mod blade;

mod provider;
pub use provider::{QrCodeFactory, QrCodeServiceProvider};

#[cfg(feature = "minijinja")]
pub use provider::add_template_functions;

/// Generation or writing failed.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// The text could not be encoded.
    Encode(EncodeError),
    /// The symbol could not be rendered.
    Render(RenderError),
    /// Local file output failed.
    Io(io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Encode(error) => error.fmt(formatter),
            Self::Render(error) => error.fmt(formatter),
            Self::Io(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(match self {
            Self::Encode(error) => error,
            Self::Render(error) => error,
            Self::Io(error) => error,
        })
    }
}

/// Configures QR encoding and rendering, equivalent to PHP's `Generator`.
///
/// Each generator starts with independent options. Reuse it to generate several images with the
/// same settings.
#[derive(Clone, Debug, Default)]
pub struct Generator {
    encoder: Encoder,
    renderer: Renderer,
}

impl Generator {
    /// Returns a fresh generator with PHP's default encoding and appearance.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Uses an explicit encoder for advanced options such as a fixed version.
    #[must_use]
    pub fn with_encoder(mut self, encoder: Encoder) -> Self {
        self.encoder = encoder;
        self
    }

    /// Uses an explicit renderer, analogous to selecting a PHP renderer for the writer.
    #[must_use]
    pub fn with_renderer(mut self, renderer: Renderer) -> Self {
        self.renderer = renderer;
        self
    }

    /// Sets the output format, equivalent to PHP's `Generator::format`.
    #[must_use]
    pub fn format(mut self, format: Format) -> Self {
        self.renderer = self.renderer.format(format);
        self
    }

    /// Sets the canvas edge, equivalent to PHP's `Generator::size`.
    #[must_use]
    pub fn size(mut self, size: u32) -> Self {
        self.renderer = self.renderer.size(size);
        self
    }

    /// Sets the quiet zone in modules, equivalent to PHP's `Generator::margin`.
    #[must_use]
    pub fn margin(mut self, margin: u32) -> Self {
        self.renderer = self.renderer.margin(margin);
        self
    }

    /// Sets text encoding, equivalent to PHP's `Generator::encoding`.
    #[must_use]
    pub fn encoding(mut self, encoding: Encoding) -> Self {
        self.encoder = self.encoder.encoding(encoding);
        self
    }

    /// Sets error correction, equivalent to PHP's `Generator::errorCorrection`.
    #[must_use]
    pub fn error_correction(mut self, correction: ErrorCorrection) -> Self {
        self.encoder = self.encoder.error_correction(correction);
        self
    }

    /// Sets foreground color, equivalent to PHP's `Generator::color`.
    #[must_use]
    pub fn color(mut self, color: Color) -> Self {
        self.renderer = self.renderer.color(color);
        self
    }

    /// Sets background color, equivalent to PHP's `Generator::backgroundColor`.
    #[must_use]
    pub fn background_color(mut self, color: Color) -> Self {
        self.renderer = self.renderer.background_color(color);
        self
    }

    /// Renders a text payload, equivalent to PHP's `Generator::generate`.
    pub fn generate(&self, text: &str) -> Result<RenderedCode, Error> {
        let symbol = self.encoder.encode(text).map_err(Error::Encode)?;
        self.renderer.render(&symbol).map_err(Error::Render)
    }

    /// Renders opaque bytes using QR byte mode without transcoding.
    pub fn generate_bytes(&self, bytes: &[u8]) -> Result<RenderedCode, Error> {
        let symbol = self.encoder.encode_bytes(bytes).map_err(Error::Encode)?;
        self.renderer.render(&symbol).map_err(Error::Render)
    }

    /// Validates and renders an EPC069-12 SEPA transfer. Simple QrCode has no equivalent.
    ///
    /// Uses raw UTF-8 at error correction level M regardless of the configured encoder.
    /// Preserves the configured renderer, including format, colors, size and margin.
    ///
    /// ```
    /// use laravel_rust_qrcode::{Format, Generator, payload::EpcSepa};
    ///
    /// let transfer = EpcSepa::new("Example Shop", "BE59000000012326").amount_cents(1_234);
    /// let png = Generator::new().format(Format::Png).margin(4).generate_sepa(&transfer)?;
    /// assert_eq!(png.content_type(), "image/png");
    /// # Ok::<(), laravel_rust_qrcode::Error>(())
    /// ```
    pub fn generate_sepa(&self, transfer: &payload::EpcSepa<'_>) -> Result<RenderedCode, Error> {
        let symbol = QrCode::encode_sepa(transfer).map_err(Error::Encode)?;
        self.renderer.render(&symbol).map_err(Error::Render)
    }

    /// Generates a code and writes it to a caller-supplied path.
    pub fn write_to(&self, text: &str, path: impl AsRef<Path>) -> Result<(), Error> {
        self.generate(text)?.write_to(path).map_err(Error::Io)
    }

    /// Generates an image response with the matching content type.
    pub fn response(&self, text: &str) -> Result<Response, Error> {
        self.generate(text).map(image_response)
    }

    /// Generates a PNG data URI suitable for an image source.
    ///
    /// The configured size, margin and colors are preserved.
    pub fn png_data_uri(&self, text: &str) -> Result<String, Error> {
        let image = self.clone().format(Format::Png).generate(text)?;
        Ok(format!(
            "data:image/png;base64,{}",
            STANDARD.encode(image.as_bytes())
        ))
    }
}

#[cfg(any(feature = "minijinja", feature = "oxblade"))]
fn template_generator(size: Option<u32>, margin: Option<u32>) -> Generator {
    let mut generator = Generator::new().encoding(Encoding::Utf8);
    if let Some(size) = size {
        generator = generator.size(size);
    }
    if let Some(margin) = margin {
        generator = generator.margin(margin);
    }
    generator
}

/// Wraps a rendered image in a Laravel response with its content type.
pub fn image_response(image: RenderedCode) -> Response {
    let content_type = image.content_type();
    image.into_bytes().with_header("content-type", content_type)
}

/// The package version.
#[must_use]
pub const fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
