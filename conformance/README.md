# Conformance

PHP is the oracle. The pinned PHP project in `php/` runs every case in `cases/` through
simplesoftwareio/simple-qrcode and writes the results to `fixtures/`. The Rust tests compare the package's
output with those fixtures.

```text
conformance/
├── cases/       inputs, one case per call or scenario, each with a stable id
├── php/         the Composer project that pins simplesoftwareio/simple-qrcode 4.2.0
├── fixtures/    PHP's output, generated and committed, with provenance
└── generate.sh  the regeneration command named in parity.toml
```

Regenerate in the pinned image (`[environment] image` in `parity.toml`), then compare:

```sh
scripts/kit parity regenerate
scripts/kit parity check     # fails if the committed fixtures differ from what PHP generates
```

Never edit a fixture by hand. The php-parity skill describes cases, diffs and differences from PHP.


## Encoding cases

The fixture count is the number of records under `cases` across generated fixture files.
Each case records the source bytes and encoded segment bytes as base64, the requested
encoding, and the mode, ECI, error correction, version, mask and border-free module rows
reported by Bacon. PHP errors have a class and message. The Rust suite independently
decodes the ordinary builder's output into bytes. For matching encodings and modes it
also forces PHP's version and mask and checks the complete matrix.

Go pins these fixtures through `[fixtures] source` and uses the same ability IDs in
`parity.toml`. A native binary API has separate tests because the PHP writer accepts
UTF-8 source text and transcodes it in byte mode.
