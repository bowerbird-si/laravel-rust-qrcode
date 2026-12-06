//! Text payloads for common QR reader actions.

use std::{fmt, fmt::Write as _};

mod sepa;

pub use sepa::EpcSepa;
#[cfg(feature = "sepa")]
pub use sepa::{Iban, Ogm};

/// A supplied value cannot be represented in the requested payload.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum PayloadError {
    /// Email address validation failed.
    Email,
    /// Coordinates are nonfinite or outside their allowed ranges.
    Coordinates,
    /// Bitcoin amount is not a nonnegative decimal.
    BitcoinAmount,
    /// SEPA BIC is not 8 or 11 ASCII letters or digits.
    SepaBic,
    /// SEPA beneficiary name is blank, longer than 70 characters, or not single-line text.
    SepaBeneficiary,
    /// SEPA IBAN is not an electronic IBAN with a valid checksum.
    SepaIban,
    /// SEPA amount is outside 1 through 99,999,999,999 cents.
    SepaAmount,
    /// SEPA purpose code is longer than four characters or is not ASCII alphanumeric.
    SepaPurpose,
    /// Both SEPA remittance fields are present.
    SepaRemittanceConflict,
    /// SEPA structured reference is longer than 35 characters or not single-line text.
    SepaStructuredReference,
    /// SEPA remittance text is longer than 140 characters or not single-line text.
    SepaRemittanceText,
    /// SEPA beneficiary-to-originator information is longer than 70 characters or not single-line text.
    SepaInformation,
    /// The SEPA payload exceeds 331 UTF-8 bytes.
    SepaTooLong,
}

impl fmt::Display for PayloadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Email => "invalid email address",
            Self::Coordinates => "latitude or longitude is outside its allowed range",
            Self::BitcoinAmount => "Bitcoin amount must be a nonnegative decimal",
            Self::SepaBic => "SEPA BIC must contain 8 or 11 ASCII letters or digits",
            Self::SepaBeneficiary => {
                "SEPA beneficiary must be a nonblank single-line name of up to 70 characters"
            }
            Self::SepaIban => "SEPA requires an electronic IBAN with a valid checksum",
            Self::SepaAmount => "SEPA amount must be between 0.01 and 999999999.99 EUR",
            Self::SepaPurpose => "SEPA purpose must contain at most four ASCII letters or digits",
            Self::SepaRemittanceConflict => {
                "SEPA structured reference and remittance text are mutually exclusive"
            }
            Self::SepaStructuredReference => {
                "SEPA structured reference must be single-line text of up to 35 characters"
            }
            Self::SepaRemittanceText => {
                "SEPA remittance text must be single-line text of up to 140 characters"
            }
            Self::SepaInformation => {
                "SEPA beneficiary-to-originator information must be single-line text of up to 70 characters"
            }
            Self::SepaTooLong => "SEPA payload exceeds 331 UTF-8 bytes",
        })
    }
}

impl std::error::Error for PayloadError {}

/// Creates the email text used by PHP's `Generator::email`.
///
/// The optional recipient must be an ASCII mailbox with a dotted domain. Reserved
/// characters in the address are percent-encoded. Query values follow PHP's form encoding.
pub fn email(to: Option<&str>, subject: Option<&str>, body: Option<&str>) -> Result<String, PayloadError> {
    let mut payload = String::from("mailto:");
    if let Some(address) = to {
        let options = email_address::Options::default()
            .with_required_tld()
            .without_display_text()
            .without_domain_literal();
        if !address.is_ascii() || email_address::EmailAddress::parse_with_options(address, options).is_err() {
            return Err(PayloadError::Email);
        }
        append_uri_component(&mut payload, address, UrlEncoding::Mailbox);
    }
    append_query(
        &mut payload,
        [("subject", subject), ("body", body)],
        UrlEncoding::Form,
    );
    Ok(payload)
}

/// Creates a coordinate payload, equivalent to PHP's `Generator::geo`.
pub fn geo(latitude: f64, longitude: f64) -> Result<String, PayloadError> {
    if !(-90.0..=90.0).contains(&latitude) || !(-180.0..=180.0).contains(&longitude) {
        return Err(PayloadError::Coordinates);
    }
    Ok(format!("geo:{latitude},{longitude}"))
}

/// Creates a dial link, equivalent to PHP's `Generator::phoneNumber`.
#[must_use]
pub fn phone_number(number: &str) -> String {
    format!("tel:{number}")
}

/// Creates an SMS URI, corresponding to PHP's `Generator::SMS`.
///
/// The body uses an escaped query parameter so reserved characters remain in the message.
/// Validate destination numbers before passing untrusted values.
#[must_use]
pub fn sms(number: Option<&str>, body: Option<&str>) -> String {
    let mut payload = format!("sms:{}", number.unwrap_or_default());
    append_query(&mut payload, [("body", body)], UrlEncoding::Percent);
    payload
}

/// Wi-Fi security type, corresponding to PHP's `Generator::wiFi` encryption option.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum WifiSecurity {
    /// An unsecured network.
    Open,
    /// A WPA or WPA2 network.
    Wpa,
    /// A WEP network.
    Wep,
}

/// Wi-Fi settings, corresponding to the arguments of PHP's `Generator::wiFi`.
#[derive(Clone, Copy)]
pub struct Wifi<'a> {
    ssid: &'a str,
    security: Option<WifiSecurity>,
    password: Option<&'a str>,
    hidden: Option<bool>,
}

impl fmt::Debug for Wifi<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Wifi")
            .field("ssid", &self.ssid)
            .field("security", &self.security)
            .field("hidden", &self.hidden)
            .finish_non_exhaustive()
    }
}

impl<'a> Wifi<'a> {
    /// Creates a Wi-Fi payload for an SSID.
    #[must_use]
    pub const fn new(ssid: &'a str) -> Self {
        Self {
            ssid,
            security: None,
            password: None,
            hidden: None,
        }
    }

    /// Sets the authentication type and password.
    #[must_use]
    pub const fn security(self, security: WifiSecurity, password: Option<&'a str>) -> Self {
        self.with_network_fields(Some(security), password)
    }

    /// Sets the authentication type and password independently. PHP accepts either field on its own.
    #[must_use]
    pub const fn with_network_fields(
        mut self,
        security: Option<WifiSecurity>,
        password: Option<&'a str>,
    ) -> Self {
        self.security = security;
        self.password = password;
        self
    }

    /// Records whether the network is hidden.
    #[must_use]
    pub const fn hidden(mut self, hidden: bool) -> Self {
        self.hidden = Some(hidden);
        self
    }

    /// Encodes the Wi-Fi settings, escaping delimiters inside field values.
    #[must_use]
    pub fn payload(self) -> String {
        let security = self.security.map(|security| match security {
            WifiSecurity::Open => "nopass",
            WifiSecurity::Wpa => "WPA",
            WifiSecurity::Wep => "WEP",
        });
        let hidden = self.hidden.map(|hidden| if hidden { "true" } else { "false" });
        let mut payload = String::from("WIFI:");
        for (key, value) in [
            ("T", security),
            ("S", Some(self.ssid)),
            ("P", self.password),
            ("H", hidden),
        ] {
            if let Some(value) = value {
                payload.push_str(key);
                payload.push(':');
                for character in value.chars() {
                    if matches!(character, '\\' | ';' | ',' | ':' | '"') {
                        payload.push('\\');
                    }
                    payload.push(character);
                }
                payload.push(';');
            }
        }
        payload.push(';');
        payload
    }
}

/// Optional parameters accepted by PHP's `Generator::BTC`.
#[derive(Clone, Copy, Debug, Default)]
#[non_exhaustive]
pub struct BitcoinOptions<'a> {
    /// Decimal amount without a currency suffix.
    pub amount: Option<&'a str>,
    /// Address label.
    pub label: Option<&'a str>,
    /// Invoice message.
    pub message: Option<&'a str>,
    /// Payment request URL.
    pub return_address: Option<&'a str>,
}

/// Creates a Bitcoin URI, equivalent to PHP's `Generator::BTC`.
///
/// Use a decimal string to preserve the amount exactly. The address is inserted
/// verbatim, so validate untrusted addresses before use.
pub fn btc(address: &str, options: BitcoinOptions<'_>) -> Result<String, PayloadError> {
    if let Some(amount) = options.amount {
        let (whole, fractional) = amount
            .split_once('.')
            .map_or((amount, None), |(whole, rest)| (whole, Some(rest)));
        let is_decimal_part = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
        if !is_decimal_part(whole) || fractional.is_some_and(|part| !is_decimal_part(part)) {
            return Err(PayloadError::BitcoinAmount);
        }
    }
    let mut payload = format!("bitcoin:{address}");
    append_query(
        &mut payload,
        [
            ("amount", options.amount),
            ("label", options.label),
            ("message", options.message),
            ("r", options.return_address),
        ],
        UrlEncoding::Form,
    );
    Ok(payload)
}

#[derive(Clone, Copy)]
enum UrlEncoding {
    Form,
    Percent,
    Mailbox,
}

fn append_query<'a>(
    output: &mut String,
    values: impl IntoIterator<Item = (&'a str, Option<&'a str>)>,
    encoding: UrlEncoding,
) {
    let mut delimiter = '?';
    for (name, value) in values {
        if let Some(value) = value {
            output.push(delimiter);
            delimiter = '&';
            output.push_str(name);
            output.push('=');
            append_uri_component(output, value, encoding);
        }
    }
}

fn append_uri_component(output: &mut String, value: &str, encoding: UrlEncoding) {
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' => output.push(char::from(byte)),
            b'~' if !matches!(encoding, UrlEncoding::Form) => output.push('~'),
            b'@' | b'+' if matches!(encoding, UrlEncoding::Mailbox) => output.push(char::from(byte)),
            b' ' if matches!(encoding, UrlEncoding::Form) => output.push('+'),
            _ => {
                let _ = write!(output, "%{byte:02X}");
            }
        }
    }
}
