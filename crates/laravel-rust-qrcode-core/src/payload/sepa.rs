use std::borrow::Cow;

use super::PayloadError;

#[cfg(feature = "sepa")]
pub use laravel_rust_iban_core::Iban;
#[cfg(feature = "sepa")]
pub use laravel_rust_ogm::Ogm;

const MAX_PAYLOAD_BYTES: usize = 331;
const MAX_AMOUNT_CENTS: u64 = 99_999_999_999;

/// Builds a UTF-8 EPC069-12 version 002 SEPA Credit Transfer payload.
///
/// Simple QrCode has no equivalent. Use [`crate::QrCode::encode_sepa`] to generate a
/// payment QR symbol at error correction level M.
///
/// ```
/// use laravel_rust_qrcode_core::payload::{EpcSepa, PayloadError};
///
/// let transfer = EpcSepa::new("Example Shop", "BE59000000012326")
///     .amount_cents(1_234)
///     .remittance_text("Invoice 1042");
/// let text = transfer.payload()?;
/// assert!(text.contains("\nEUR12.34\n"));
/// # Ok::<(), PayloadError>(())
/// ```
#[derive(Clone)]
pub struct EpcSepa<'a> {
    beneficiary: &'a str,
    iban: &'a str,
    bic: &'a str,
    amount_cents: Option<u64>,
    purpose: &'a str,
    structured_reference: Cow<'a, str>,
    remittance_text: &'a str,
    information: &'a str,
}

impl<'a> EpcSepa<'a> {
    /// Starts a transfer with a payee name and uppercase electronic IBAN without spaces.
    ///
    /// For example, pass `"Example Shop"` and `"BE59000000012326"`. The raw IBAN is
    /// checked for general format and checksum, not country-specific account structure.
    #[must_use]
    pub const fn new(beneficiary: &'a str, iban: &'a str) -> Self {
        Self {
            beneficiary,
            iban,
            bic: "",
            amount_cents: None,
            purpose: "",
            structured_reference: Cow::Borrowed(""),
            remittance_text: "",
            information: "",
        }
    }

    /// Starts a transfer with a validated IBAN, using its electronic form.
    ///
    /// For example, pass an IBAN returned by `Iban::parse("BE59 0000 0001 2326")`.
    #[cfg(feature = "sepa")]
    #[must_use]
    pub fn from_iban(beneficiary: &'a str, iban: &'a Iban) -> Self {
        Self::new(beneficiary, iban.machine_format())
    }

    /// Sets the bank identifier, for example `"TESTBEBB"` (8 or 11 ASCII letters or digits).
    /// An empty string omits it.
    #[must_use]
    pub const fn bic(mut self, bic: &'a str) -> Self {
        self.bic = bic;
        self
    }

    /// Sets the EUR amount as integer cents, for example `1_234` for `EUR12.34`.
    ///
    /// The allowed range is 1 through 99,999,999,999 cents. Leave unset to omit the amount.
    #[must_use]
    pub const fn amount_cents(mut self, cents: u64) -> Self {
        self.amount_cents = Some(cents);
        self
    }

    /// Sets a payment purpose code, for example `"GDDS"` (up to 4 ASCII letters or digits).
    /// An empty string omits it.
    #[must_use]
    pub const fn purpose(mut self, purpose: &'a str) -> Self {
        self.purpose = purpose;
        self
    }

    /// Sets an already validated creditor reference, for example `"RF63INV1042"`.
    ///
    /// Accepts up to 35 characters. An empty string omits it. Do not combine with
    /// [`Self::remittance_text`]. This does not check scheme-specific syntax or checksums.
    #[must_use]
    pub fn structured_reference(mut self, reference: &'a str) -> Self {
        self.structured_reference = Cow::Borrowed(reference);
        self
    }

    /// Sets a validated Belgian OGM/VCS reference in its formatted form.
    ///
    /// For example, `Ogm::from_base("0000000123")` yields `+++000/0000/12326+++`.
    /// Like [`Self::structured_reference`], this cannot be combined with remittance text.
    #[cfg(feature = "sepa")]
    #[must_use]
    pub fn ogm_reference(mut self, reference: &Ogm) -> Self {
        self.structured_reference = Cow::Owned(reference.to_string());
        self
    }

    /// Sets an unstructured note, for example `"Invoice 1042"`.
    ///
    /// Accepts up to 140 characters. An empty string omits it. Do not combine with
    /// a structured reference.
    #[must_use]
    pub const fn remittance_text(mut self, text: &'a str) -> Self {
        self.remittance_text = text;
        self
    }

    /// Sets beneficiary-to-originator information, for example `"Customer 42"`.
    ///
    /// Accepts up to 70 characters. An empty string omits it.
    #[must_use]
    pub const fn information(mut self, information: &'a str) -> Self {
        self.information = information;
        self
    }

    /// Returns validated LF-delimited text, beginning with `BCD\n002\n1\nSCT\n`.
    ///
    /// The result has no trailing separator and is at most 331 UTF-8 bytes.
    /// Invalid fields return the corresponding SEPA [`PayloadError`].
    pub fn payload(&self) -> Result<String, PayloadError> {
        if !self.bic.is_empty()
            && (!matches!(self.bic.len(), 8 | 11) || !self.bic.bytes().all(|b| b.is_ascii_alphanumeric()))
        {
            return Err(PayloadError::SepaBic);
        }
        if !valid_text(self.beneficiary, 70) || self.beneficiary.trim().is_empty() {
            return Err(PayloadError::SepaBeneficiary);
        }
        if !valid_iban(self.iban) {
            return Err(PayloadError::SepaIban);
        }

        let amount = match self.amount_cents {
            None => String::new(),
            Some(cents @ 1..=MAX_AMOUNT_CENTS) => format!("EUR{}.{:02}", cents / 100, cents % 100),
            Some(_) => return Err(PayloadError::SepaAmount),
        };
        if self.purpose.len() > 4 || !self.purpose.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Err(PayloadError::SepaPurpose);
        }
        if !self.structured_reference.is_empty() && !self.remittance_text.is_empty() {
            return Err(PayloadError::SepaRemittanceConflict);
        }
        for (text, max_chars, error) in [
            (
                self.structured_reference.as_ref(),
                35,
                PayloadError::SepaStructuredReference,
            ),
            (self.remittance_text, 140, PayloadError::SepaRemittanceText),
            (self.information, 70, PayloadError::SepaInformation),
        ] {
            if !valid_text(text, max_chars) {
                return Err(error);
            }
        }

        let mut payload = [
            "BCD",
            "002",
            "1",
            "SCT",
            self.bic,
            self.beneficiary,
            self.iban,
            &amount,
            self.purpose,
            self.structured_reference.as_ref(),
            self.remittance_text,
            self.information,
        ]
        .join("\n");
        payload.truncate(payload.trim_end_matches('\n').len());
        if payload.len() > MAX_PAYLOAD_BYTES {
            return Err(PayloadError::SepaTooLong);
        }
        Ok(payload)
    }
}

fn valid_text(text: &str, max_chars: usize) -> bool {
    text.chars()
        .enumerate()
        .all(|(index, ch)| index < max_chars && !ch.is_control() && !matches!(ch, '\u{2028}' | '\u{2029}'))
}

fn valid_iban(iban: &str) -> bool {
    let Some((prefix, bban)) = iban.as_bytes().split_first_chunk::<4>() else {
        return false;
    };
    let [a, b, d1, d2] = *prefix;
    if !(11..=30).contains(&bban.len())
        || !a.is_ascii_uppercase()
        || !b.is_ascii_uppercase()
        || !d1.is_ascii_digit()
        || !d2.is_ascii_digit()
        || !(2..=98).contains(&((d1 - b'0') * 10 + (d2 - b'0')))
        || !bban.iter().all(|b| b.is_ascii_digit() || b.is_ascii_uppercase())
    {
        return false;
    }

    // ISO 13616: move the first four bytes to the end and expand A..Z to 10..35.
    // Reduce at each step so even a maximum-length IBAN fits in a u16.
    bban.iter().chain(prefix).fold(0u16, |remainder, &b| {
        if b.is_ascii_uppercase() {
            (remainder * 100 + u16::from(b - b'A') + 10) % 97
        } else {
            (remainder * 10 + u16::from(b - b'0')) % 97
        }
    }) == 1
}
