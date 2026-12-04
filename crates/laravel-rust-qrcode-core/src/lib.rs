//! QR encoding and rendering without a web framework.

mod encoding;
mod symbol;

pub use encoding::{Encoding, EncodingError};
pub use symbol::{EncodeError, Encoder, ErrorCorrection, ErrorCorrectionParseError, Mode, QrCode};
