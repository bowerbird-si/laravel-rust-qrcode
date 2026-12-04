//! QR encoding and rendering without a web framework.

mod encoding;
pub mod payload;
mod render;
mod symbol;

pub use encoding::{Encoding, EncodingError};
pub use render::{Color, Format, FormatParseError, RenderError, RenderedCode, Renderer};
pub use symbol::{EncodeError, Encoder, ErrorCorrection, ErrorCorrectionParseError, Mode, QrCode};
