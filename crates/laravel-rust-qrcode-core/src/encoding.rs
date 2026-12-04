use std::{borrow::Cow, fmt, str::FromStr};

/// Character encoding for QR byte-mode data, equivalent to PHP's `Generator::encoding`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[non_exhaustive]
pub enum Encoding {
    /// ISO-8859-1, the PHP default.
    #[default]
    Latin1,
    /// ISO-8859-2.
    Iso8859_2,
    /// ISO-8859-3.
    Iso8859_3,
    /// ISO-8859-4.
    Iso8859_4,
    /// ISO-8859-5.
    Iso8859_5,
    /// ISO-8859-6.
    Iso8859_6,
    /// ISO-8859-7.
    Iso8859_7,
    /// ISO-8859-8.
    Iso8859_8,
    /// ISO-8859-9.
    Iso8859_9,
    /// ISO-8859-10.
    Iso8859_10,
    /// ISO-8859-11.
    Iso8859_11,
    /// ISO-8859-13.
    Iso8859_13,
    /// ISO-8859-14.
    Iso8859_14,
    /// ISO-8859-15.
    Iso8859_15,
    /// ISO-8859-16.
    Iso8859_16,
    /// Shift JIS, which also enables native QR Kanji mode.
    ShiftJis,
    /// Windows-1250.
    Windows1250,
    /// Windows-1251.
    Windows1251,
    /// Windows-1252.
    Windows1252,
    /// Windows-1256.
    Windows1256,
    /// UTF-16 in big-endian byte order, without a byte order mark.
    Utf16Be,
    /// UTF-8.
    Utf8,
    /// Seven-bit ASCII.
    Ascii,
    /// GBK.
    Gbk,
    /// EUC-KR.
    EucKr,
}

/// A label is unavailable or the input cannot be represented in the selected encoding.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum EncodingError {
    /// A caller-provided label names an unsupported character encoding.
    Unsupported(String),
    /// The encoding cannot represent every input character.
    Unrepresentable(Encoding),
}

impl fmt::Display for EncodingError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported(label) => write!(formatter, "unsupported QR encoding {label}"),
            Self::Unrepresentable(encoding) => {
                write!(formatter, "input cannot be represented in {encoding}")
            }
        }
    }
}

impl std::error::Error for EncodingError {}

const CHARSETS: &[(Encoding, &str, u8)] = &[
    (Encoding::Latin1, "ISO-8859-1", 3),
    (Encoding::Iso8859_2, "ISO-8859-2", 4),
    (Encoding::Iso8859_3, "ISO-8859-3", 5),
    (Encoding::Iso8859_4, "ISO-8859-4", 6),
    (Encoding::Iso8859_5, "ISO-8859-5", 7),
    (Encoding::Iso8859_6, "ISO-8859-6", 8),
    (Encoding::Iso8859_7, "ISO-8859-7", 9),
    (Encoding::Iso8859_8, "ISO-8859-8", 10),
    (Encoding::Iso8859_9, "ISO-8859-9", 11),
    (Encoding::Iso8859_10, "ISO-8859-10", 12),
    (Encoding::Iso8859_11, "ISO-8859-11", 13),
    (Encoding::Iso8859_13, "ISO-8859-13", 15),
    (Encoding::Iso8859_14, "ISO-8859-14", 16),
    (Encoding::Iso8859_15, "ISO-8859-15", 17),
    (Encoding::Iso8859_16, "ISO-8859-16", 18),
    (Encoding::ShiftJis, "SHIFT-JIS", 20),
    (Encoding::Windows1250, "WINDOWS-1250", 21),
    (Encoding::Windows1251, "WINDOWS-1251", 22),
    (Encoding::Windows1252, "WINDOWS-1252", 23),
    (Encoding::Windows1256, "WINDOWS-1256", 24),
    (Encoding::Utf16Be, "UTF-16BE", 25),
    (Encoding::Utf8, "UTF-8", 26),
    (Encoding::Ascii, "ASCII", 27),
    (Encoding::Gbk, "GBK", 29),
    (Encoding::EucKr, "EUC-KR", 30),
];

impl FromStr for Encoding {
    type Err = EncodingError;

    fn from_str(label: &str) -> Result<Self, Self::Err> {
        if label.eq_ignore_ascii_case("SHIFT_JIS") {
            return Ok(Self::ShiftJis);
        }
        if label.eq_ignore_ascii_case("US-ASCII") {
            return Ok(Self::Ascii);
        }
        CHARSETS
            .iter()
            .find_map(|&(encoding, name, _)| label.eq_ignore_ascii_case(name).then_some(encoding))
            .ok_or_else(|| EncodingError::Unsupported(label.to_owned()))
    }
}

impl fmt::Display for Encoding {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = CHARSETS
            .iter()
            .find(|row| row.0 == *self)
            .map_or("unknown", |row| row.1);
        formatter.write_str(name)
    }
}

impl Encoding {
    pub(crate) fn eci(self) -> Option<u8> {
        (self != Self::Latin1)
            .then(|| CHARSETS.iter().find(|row| row.0 == self).map(|row| row.2))
            .flatten()
    }

    pub(crate) fn encode(self, text: &str) -> Result<Cow<'_, [u8]>, EncodingError> {
        let invalid = || EncodingError::Unrepresentable(self);
        let encoding = match self {
            Self::Utf8 => return Ok(Cow::Borrowed(text.as_bytes())),
            Self::Utf16Be => {
                return Ok(Cow::Owned(
                    text.encode_utf16().flat_map(u16::to_be_bytes).collect(),
                ));
            }
            Self::Ascii => {
                return text
                    .is_ascii()
                    .then_some(Cow::Borrowed(text.as_bytes()))
                    .ok_or_else(invalid);
            }
            Self::Latin1 | Self::Iso8859_9 | Self::Iso8859_11 => {
                return text
                    .chars()
                    .map(|character| {
                        match self {
                            Self::Iso8859_9 => latin5(character),
                            Self::Iso8859_11 => thai(character),
                            _ => u8::try_from(u32::from(character)).ok(),
                        }
                        .ok_or_else(invalid)
                    })
                    .collect::<Result<Vec<_>, _>>()
                    .map(Cow::Owned);
            }
            Self::Iso8859_2 => encoding_rs::ISO_8859_2,
            Self::Iso8859_3 => encoding_rs::ISO_8859_3,
            Self::Iso8859_4 => encoding_rs::ISO_8859_4,
            Self::Iso8859_5 => encoding_rs::ISO_8859_5,
            Self::Iso8859_6 => encoding_rs::ISO_8859_6,
            Self::Iso8859_7 => encoding_rs::ISO_8859_7,
            Self::Iso8859_8 => encoding_rs::ISO_8859_8,
            Self::Iso8859_10 => encoding_rs::ISO_8859_10,
            Self::Iso8859_13 => encoding_rs::ISO_8859_13,
            Self::Iso8859_14 => encoding_rs::ISO_8859_14,
            Self::Iso8859_15 => encoding_rs::ISO_8859_15,
            Self::Iso8859_16 => encoding_rs::ISO_8859_16,
            Self::Windows1250 => encoding_rs::WINDOWS_1250,
            Self::Windows1251 => encoding_rs::WINDOWS_1251,
            Self::Windows1252 => encoding_rs::WINDOWS_1252,
            Self::Windows1256 => encoding_rs::WINDOWS_1256,
            Self::ShiftJis => encoding_rs::SHIFT_JIS,
            Self::Gbk => encoding_rs::GBK,
            Self::EucKr => encoding_rs::EUC_KR,
        };
        let (bytes, _, lossy) = encoding.encode(text);
        if lossy { Err(invalid()) } else { Ok(bytes) }
    }
}

fn latin5(character: char) -> Option<u8> {
    match character {
        'Ğ' => Some(0xD0),
        'İ' => Some(0xDD),
        'Ş' => Some(0xDE),
        'ğ' => Some(0xF0),
        'ı' => Some(0xFD),
        'ş' => Some(0xFE),
        'Ð' | 'Ý' | 'Þ' | 'ð' | 'ý' | 'þ' => None,
        character => u8::try_from(u32::from(character)).ok(),
    }
}

fn thai(character: char) -> Option<u8> {
    match character {
        '\u{0}'..='\u{A0}' => u8::try_from(u32::from(character)).ok(),
        'ก'..='ฺ' | '฿'..='๛' => u8::try_from(u32::from(character) - 0xD60).ok(),
        _ => None,
    }
}
