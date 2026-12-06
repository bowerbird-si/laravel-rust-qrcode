use std::{fmt, str::FromStr};

use qrcodegen::{Mask, QrCodeEcc, QrSegment, QrSegmentMode, Version};

use crate::{
    Encoding, EncodingError,
    payload::{EpcSepa, PayloadError},
};

/// Redundancy level, equivalent to PHP's `Generator::errorCorrection`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[non_exhaustive]
pub enum ErrorCorrection {
    /// Low correction, the PHP default.
    #[default]
    Low,
    /// Medium correction.
    Medium,
    /// Quartile correction.
    Quartile,
    /// High correction.
    High,
}

/// A label other than L, M, Q or H was passed to the correction-level parser.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ErrorCorrectionParseError(String);

impl fmt::Display for ErrorCorrectionParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "unsupported QR error correction level {}", self.0)
    }
}

impl std::error::Error for ErrorCorrectionParseError {}

impl FromStr for ErrorCorrection {
    type Err = ErrorCorrectionParseError;

    fn from_str(label: &str) -> Result<Self, Self::Err> {
        match label.as_bytes() {
            [b'L' | b'l'] => Ok(Self::Low),
            [b'M' | b'm'] => Ok(Self::Medium),
            [b'Q' | b'q'] => Ok(Self::Quartile),
            [b'H' | b'h'] => Ok(Self::High),
            _ => Err(ErrorCorrectionParseError(label.to_owned())),
        }
    }
}

impl From<ErrorCorrection> for QrCodeEcc {
    fn from(level: ErrorCorrection) -> Self {
        match level {
            ErrorCorrection::Low => Self::Low,
            ErrorCorrection::Medium => Self::Medium,
            ErrorCorrection::Quartile => Self::Quartile,
            ErrorCorrection::High => Self::High,
        }
    }
}

/// Data mode used by the symbol.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum Mode {
    /// ASCII digits.
    Numeric,
    /// The QR alphanumeric alphabet.
    Alphanumeric,
    /// A byte sequence.
    Byte,
    /// Double-byte Shift JIS characters in the QR Kanji ranges.
    Kanji,
}

/// A payload could not be made into a QR symbol.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum EncodeError {
    /// No payload bytes were provided.
    Empty,
    /// The text does not fit the selected encoding.
    Encoding(EncodingError),
    /// A structured payload failed validation.
    Payload(PayloadError),
    /// The data does not fit the requested version and correction level.
    TooLong,
    /// The requested QR version is outside 1 through 40.
    InvalidVersion(u8),
    /// The requested mask is outside 0 through 7.
    InvalidMask(u8),
}

impl fmt::Display for EncodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => formatter.write_str("QR payload is empty"),
            Self::Encoding(error) => error.fmt(formatter),
            Self::Payload(error) => error.fmt(formatter),
            Self::TooLong => formatter.write_str("QR payload exceeds symbol capacity"),
            Self::InvalidVersion(version) => write!(formatter, "invalid QR version {version}"),
            Self::InvalidMask(mask) => write!(formatter, "invalid QR mask {mask}"),
        }
    }
}

impl std::error::Error for EncodeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Encoding(error) => Some(error),
            Self::Payload(error) => Some(error),
            _ => None,
        }
    }
}

/// Options for encoding text into a reusable module matrix.
#[derive(Clone, Copy, Debug, Default)]
pub struct Encoder {
    encoding: Encoding,
    correction: ErrorCorrection,
    version: Option<u8>,
    mask: Option<u8>,
}

impl Encoder {
    /// Starts with the same encoding and error correction defaults as PHP.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the byte-mode character encoding, as in PHP's `Generator::encoding`.
    #[must_use]
    pub fn encoding(mut self, encoding: Encoding) -> Self {
        self.encoding = encoding;
        self
    }

    /// Sets the correction level, as in PHP's `Generator::errorCorrection`.
    #[must_use]
    pub fn error_correction(mut self, correction: ErrorCorrection) -> Self {
        self.correction = correction;
        self
    }

    /// Forces a QR version from 1 to 40, like PHP's advanced `Writer::writeString` option.
    ///
    /// An invalid version or a payload that cannot fit fails at encode time.
    #[must_use]
    pub fn version(mut self, version: u8) -> Self {
        self.version = Some(version);
        self
    }

    /// Forces a mask from 0 to 7 for reproducible symbols.
    #[must_use]
    pub fn mask(mut self, mask: u8) -> Self {
        self.mask = Some(mask);
        self
    }

    /// Encodes a text payload, equivalent to the encoding step of PHP's `Generator::generate`.
    pub fn encode(self, text: &str) -> Result<QrCode, EncodeError> {
        if text.is_empty() {
            return Err(EncodeError::Empty);
        }
        // Model 2 tops out at 7089 characters in numeric mode. A source character
        // can take up to four UTF-8 bytes before transcoding.
        if text.len() > 7089 * 4 {
            return Err(EncodeError::TooLong);
        }
        if self.encoding == Encoding::ShiftJis {
            let bytes = self.encoding.encode(text).map_err(EncodeError::Encoding)?;
            if let Some(segment) = kanji_segment(&bytes) {
                return self.symbol(Mode::Kanji, None, segment);
            }
            return self.symbol(Mode::Byte, self.encoding.eci(), QrSegment::make_bytes(&bytes));
        }

        if QrSegment::is_numeric(text) {
            return self.symbol(Mode::Numeric, None, QrSegment::make_numeric(text));
        }
        if QrSegment::is_alphanumeric(text) {
            return self.symbol(Mode::Alphanumeric, None, QrSegment::make_alphanumeric(text));
        }

        let bytes = self.encoding.encode(text).map_err(EncodeError::Encoding)?;
        self.symbol(Mode::Byte, self.encoding.eci(), QrSegment::make_bytes(&bytes))
    }

    /// Encodes opaque bytes in QR byte mode without transcoding or marking a character set.
    pub fn encode_bytes(self, bytes: &[u8]) -> Result<QrCode, EncodeError> {
        if bytes.is_empty() {
            return Err(EncodeError::Empty);
        }
        // Version 40 at low correction has room for at most 2953 bytes.
        if bytes.len() > 2953 {
            return Err(EncodeError::TooLong);
        }
        self.symbol(Mode::Byte, None, QrSegment::make_bytes(bytes))
    }

    fn symbol(self, mode: Mode, eci: Option<u8>, segment: QrSegment) -> Result<QrCode, EncodeError> {
        self.symbol_with_max_version(mode, eci, segment, Version::MAX)
    }

    fn symbol_with_max_version(
        self,
        mode: Mode,
        eci: Option<u8>,
        segment: QrSegment,
        max_version: Version,
    ) -> Result<QrCode, EncodeError> {
        let (min, max) = match self.version {
            Some(version @ 1..=40) => (Version::new(version), Version::new(version)),
            Some(version) => return Err(EncodeError::InvalidVersion(version)),
            None => (Version::MIN, max_version),
        };
        let mask = match self.mask {
            Some(mask @ 0..=7) => Some(Mask::new(mask)),
            Some(mask) => return Err(EncodeError::InvalidMask(mask)),
            None => None,
        };

        let mut segments = Vec::with_capacity(2);
        if let Some(eci) = eci {
            segments.push(QrSegment::make_eci(u32::from(eci)));
        }
        segments.push(segment);

        let matrix = qrcodegen::QrCode::encode_segments_advanced(
            &segments,
            self.correction.into(),
            min,
            max,
            mask,
            false,
        )
        .map_err(|_| EncodeError::TooLong)?;
        Ok(QrCode {
            matrix,
            mode,
            eci,
            correction: self.correction,
        })
    }
}

/// A square QR module matrix independent of the output format and margin.
#[derive(Clone)]
pub struct QrCode {
    matrix: qrcodegen::QrCode,
    mode: Mode,
    eci: Option<u8>,
    correction: ErrorCorrection,
}

impl fmt::Debug for QrCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("QrCode")
            .field("version", &self.version())
            .field("mode", &self.mode)
            .field("mask", &self.mask())
            .field("error_correction", &self.correction)
            .finish_non_exhaustive()
    }
}

impl QrCode {
    /// Encodes text with the PHP defaults.
    pub fn encode(text: &str) -> Result<Self, EncodeError> {
        Encoder::new().encode(text)
    }

    /// Encodes an EPC069-12 SEPA transfer at error correction level M and at most version 13.
    ///
    /// Simple QrCode has no SEPA helper. The payload declares UTF-8, so the symbol uses
    /// raw byte mode without ECI. This keeps the full 331-byte payload within version 13.
    ///
    /// ```
    /// use laravel_rust_qrcode_core::{ErrorCorrection, QrCode, payload::EpcSepa};
    ///
    /// let transfer = EpcSepa::new("Example Shop", "BE59000000012326");
    /// let symbol = QrCode::encode_sepa(&transfer)?;
    /// assert_eq!(symbol.error_correction(), ErrorCorrection::Medium);
    /// # Ok::<(), laravel_rust_qrcode_core::EncodeError>(())
    /// ```
    pub fn encode_sepa(transfer: &EpcSepa<'_>) -> Result<Self, EncodeError> {
        let payload = transfer.payload().map_err(EncodeError::Payload)?;
        Encoder::new()
            .error_correction(ErrorCorrection::Medium)
            .symbol_with_max_version(
                Mode::Byte,
                None,
                QrSegment::make_bytes(payload.as_bytes()),
                Version::new(13),
            )
    }

    /// The width and height in modules, excluding the quiet zone.
    #[must_use]
    pub fn width(&self) -> usize {
        self.matrix.size() as usize
    }

    /// The QR version, from 1 to 40.
    #[must_use]
    pub fn version(&self) -> u8 {
        self.matrix.version().value()
    }

    /// The QR mask index, from 0 to 7.
    #[must_use]
    pub fn mask(&self) -> u8 {
        self.matrix.mask().value()
    }

    /// The level of redundancy encoded in the symbol.
    #[must_use]
    pub fn error_correction(&self) -> ErrorCorrection {
        self.correction
    }

    /// The symbol's data mode.
    #[must_use]
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// The ECI assignment, if an ECI header was written.
    #[must_use]
    pub fn eci(&self) -> Option<u8> {
        self.eci
    }

    /// Reads a module by column and row. Coordinates outside the matrix return `None`.
    #[must_use]
    pub fn is_dark(&self, x: usize, y: usize) -> Option<bool> {
        (x < self.width() && y < self.width()).then(|| self.matrix.get_module(x as i32, y as i32))
    }
}

fn kanji_segment(bytes: &[u8]) -> Option<QrSegment> {
    let (chunks, remainder) = bytes.as_chunks::<2>();
    if !remainder.is_empty() {
        return None;
    }

    let mut bits = Vec::with_capacity(chunks.len() * 13);
    for pair in chunks {
        let code = u16::from_be_bytes(*pair);
        let offset = match code {
            0x8140..=0x9FFC => code - 0x8140,
            0xE040..=0xEBBF => code - 0xC140,
            _ => return None,
        };
        let value = (offset >> 8) * 0xC0 + (offset & 0xFF);
        bits.extend((0..13).rev().map(|bit| (value >> bit) & 1 != 0));
    }
    Some(QrSegment::new(QrSegmentMode::Kanji, bytes.len() / 2, bits))
}
