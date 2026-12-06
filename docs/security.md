# QR code output and payment data

A SEPA payment QR code carries payment instructions in plain text. Anyone who can scan the code can read the encoded account and remittance details.

## What validation covers

- The raw IBAN path requires an uppercase electronic IBAN without spaces. It checks the
  general structure and ISO 13616 checksum. Use the typed IBAN path for country-specific
  validation and to normalize a printed account number.
- The builder checks the BIC and purpose code shape, text lengths, and the total size.
  It rejects embedded control characters, carriage returns and line separators.
- Use only one remittance field. The raw structured reference is checked for length and
  single-line text but not for a scheme-specific checksum. Use `ogm_reference` for a
  validated Belgian OGM/VCS or validate an ISO 11649 RF reference before supplying it.

## What to check in your application

Generate the code from trusted invoice data and print the payee and payment details
alongside it for comparison. The helper does not verify account ownership, payment
eligibility, or whether the receiving bank accepts a reference format. Include a BIC when
required, such as for an SCT involving a non-EEA scheme participant.

## QR codes in templates

The SVG renderer encodes the payload as QR modules without copying payload text
into the markup. Blade values marked as HTML are still treated as payload text,
not inserted as markup. The Blade component parses colors into RGB channels and
does not copy extra attributes into the SVG.

A scannable code can still contain an untrusted URL. Validate the destination
separately if your application promises a trusted link.

See the [security policy](../SECURITY.md) for vulnerability reporting.
