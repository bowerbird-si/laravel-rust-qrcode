use std::{fmt, fmt::Write as _, io, path::Path, str::FromStr};

use crate::QrCode;

/// Output format, equivalent to PHP's `Generator::format`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[non_exhaustive]
pub enum Format {
    /// Scalable Vector Graphics.
    #[default]
    Svg,
    /// Portable Network Graphics.
    Png,
    /// Encapsulated PostScript.
    Eps,
}

impl Format {
    /// MIME type of the rendered code.
    #[must_use]
    pub const fn content_type(self) -> &'static str {
        match self {
            Self::Svg => "image/svg+xml",
            Self::Png => "image/png",
            Self::Eps => "application/postscript",
        }
    }
}

/// A format label does not name one of the supported output formats.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FormatParseError;

impl fmt::Display for FormatParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("QR output format must be svg, png or eps")
    }
}

impl std::error::Error for FormatParseError {}

impl FromStr for Format {
    type Err = FormatParseError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "svg" => Ok(Self::Svg),
            "png" => Ok(Self::Png),
            "eps" => Ok(Self::Eps),
            _ => Err(FormatParseError),
        }
    }
}

/// RGB channels and alpha, equivalent to PHP's `Generator::createColor`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Color([u8; 4]);

impl Color {
    /// Black with full opacity.
    pub const BLACK: Self = Self::rgb(0, 0, 0);
    /// White with full opacity.
    pub const WHITE: Self = Self::rgb(255, 255, 255);

    /// Creates an opaque RGB color.
    #[must_use]
    pub const fn rgb(red: u8, green: u8, blue: u8) -> Self {
        Self::rgba(red, green, blue, 255)
    }

    /// Creates an RGBA color with alpha in 0 through 255. PHP takes 0 through 100 instead.
    #[must_use]
    pub const fn rgba(red: u8, green: u8, blue: u8, alpha: u8) -> Self {
        Self([red, green, blue, alpha])
    }

    /// Returns the red, green, blue and alpha channels.
    #[must_use]
    pub const fn channels(self) -> [u8; 4] {
        self.0
    }

    fn over(self, background: Self) -> Self {
        let [red, green, blue, alpha] = self.0;
        let [back_red, back_green, back_blue, back_alpha] = background.0;
        let foreground_coverage = u32::from(alpha) * 255;
        let background_coverage = u32::from(back_alpha) * u32::from(255 - alpha);
        let coverage = foreground_coverage + background_coverage;
        if coverage == 0 {
            return Self::rgba(0, 0, 0, 0);
        }
        let blend = |front, back| {
            ((u32::from(front) * foreground_coverage + u32::from(back) * background_coverage + coverage / 2)
                / coverage) as u8
        };
        Self::rgba(
            blend(red, back_red),
            blend(green, back_green),
            blend(blue, back_blue),
            ((coverage + 127) / 255) as u8,
        )
    }

    fn svg_fill(self) -> String {
        let [red, green, blue, alpha] = self.0;
        format!(
            "fill=\"#{red:02x}{green:02x}{blue:02x}\" fill-opacity=\"{:.6}\"",
            f64::from(alpha) / 255.0
        )
    }

    fn postscript_rgb(self) -> String {
        let [red, green, blue, _] = self.0;
        let scale = |channel| f64::from(channel) / 255.0;
        format!(
            "{:.6} {:.6} {:.6} setrgbcolor",
            scale(red),
            scale(green),
            scale(blue)
        )
    }
}

/// An image could not be rendered.
#[derive(Debug)]
#[non_exhaustive]
pub enum RenderError {
    /// Output size or margin exceeds its documented bound.
    Dimensions,
    /// A raster would have less than one pixel per module.
    RasterTooSmall,
    /// PNG encoding failed.
    Png(png::EncodingError),
}

impl fmt::Display for RenderError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Dimensions => formatter.write_str("invalid QR canvas size or margin"),
            Self::RasterTooSmall => formatter.write_str("QR canvas needs at least one pixel per module"),
            Self::Png(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for RenderError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Png(error) => Some(error),
            _ => None,
        }
    }
}

/// Appearance of a rendered symbol, corresponding to PHP's `Generator::getRendererStyle`.
#[derive(Clone, Debug)]
pub struct Renderer {
    format: Format,
    size: u32,
    margin: u32,
    color: Color,
    background: Color,
}

impl Default for Renderer {
    fn default() -> Self {
        Self {
            format: Format::Svg,
            size: 100,
            margin: 0,
            color: Color::BLACK,
            background: Color::WHITE,
        }
    }
}

impl Renderer {
    /// Creates a renderer with the PHP defaults.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the output format, equivalent to PHP's `Generator::format`.
    #[must_use]
    pub fn format(mut self, format: Format) -> Self {
        self.format = format;
        self
    }

    /// Sets the square canvas edge, including margins, equivalent to PHP's `Generator::size`.
    ///
    /// The supported range is 1 through 4096 pixels or PostScript points.
    #[must_use]
    pub fn size(mut self, size: u32) -> Self {
        self.size = size;
        self
    }

    /// Sets the quiet-zone width in modules, equivalent to PHP's `Generator::margin`.
    ///
    /// The supported range is 0 through 64 modules on each side.
    #[must_use]
    pub fn margin(mut self, margin: u32) -> Self {
        self.margin = margin;
        self
    }

    /// Sets the foreground color, equivalent to PHP's `Generator::color`.
    #[must_use]
    pub fn color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    /// Sets the background color, equivalent to PHP's `Generator::backgroundColor`.
    #[must_use]
    pub fn background_color(mut self, color: Color) -> Self {
        self.background = color;
        self
    }

    /// Renders an encoded symbol, equivalent to the rendering stage of PHP's `Generator::generate`.
    pub fn render(&self, symbol: &QrCode) -> Result<RenderedCode, RenderError> {
        if !(1..=4096).contains(&self.size) || self.margin > 64 {
            return Err(RenderError::Dimensions);
        }
        let width = symbol.width() as u32 + 2 * self.margin;
        let output = match self.format {
            Format::Svg => self.svg(symbol, width).into_bytes(),
            Format::Png => self.png(symbol, width)?,
            Format::Eps => self.eps(symbol, width).into_bytes(),
        };
        Ok(RenderedCode {
            format: self.format,
            bytes: output,
        })
    }

    fn svg(&self, symbol: &QrCode, width: u32) -> String {
        let size = self.size;
        let mut output = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{size}\" height=\"{size}\" viewBox=\"0 0 {width} {width}\"><rect width=\"{width}\" height=\"{width}\" {}/><path {} d=\"",
            self.background.svg_fill(),
            self.color.svg_fill(),
        );
        let _ = write_runs(symbol, self.margin, |x, y, length| {
            write!(output, "M{x} {y}h{length}v1h-{length}z")
        });
        output.push_str("\"/></svg>");
        output
    }

    fn png(&self, symbol: &QrCode, width: u32) -> Result<Vec<u8>, RenderError> {
        let size = self.size;
        if size < width {
            return Err(RenderError::RasterTooSmall);
        }
        let mut rgba = Vec::with_capacity((size * size * 4) as usize);
        let foreground = self.color.over(self.background).channels();
        let background = self.background.channels();
        for y in 0..size {
            let row = ((2 * y + 1) * width / (2 * size)).checked_sub(self.margin);
            for x in 0..size {
                let col = ((2 * x + 1) * width / (2 * size)).checked_sub(self.margin);
                let dark = col
                    .zip(row)
                    .and_then(|(col, row)| symbol.is_dark(col as usize, row as usize));
                rgba.extend(if dark == Some(true) {
                    foreground
                } else {
                    background
                });
            }
        }

        let mut output = Vec::new();
        let mut encoder = png::Encoder::new(&mut output, size, size);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(RenderError::Png)?;
        writer.write_image_data(&rgba).map_err(RenderError::Png)?;
        writer.finish().map_err(RenderError::Png)?;
        Ok(output)
    }

    fn eps(&self, symbol: &QrCode, width: u32) -> String {
        let size = self.size;
        let scale = f64::from(size) / f64::from(width);
        let mut output = format!(
            "%!PS-Adobe-3.0 EPSF-3.0\n%%BoundingBox: 0 0 {size} {size}\n%%EndComments\ngsave\n0 {size} translate\n{scale:.9} -{scale:.9} scale\n"
        );
        if self.background.channels()[3] != 0 {
            let _ = writeln!(
                output,
                "{}\n0 0 {width} {width} rectfill",
                self.background.over(Color::WHITE).postscript_rgb()
            );
        }
        let _ = writeln!(
            output,
            "{}",
            self.color
                .over(self.background)
                .over(Color::WHITE)
                .postscript_rgb()
        );
        let _ = write_runs(symbol, self.margin, |x, y, length| {
            writeln!(output, "{x} {y} {length} 1 rectfill")
        });
        output.push_str("grestore\n%%EOF\n");
        output
    }
}

fn write_runs(
    symbol: &QrCode,
    margin: u32,
    mut write: impl FnMut(u32, u32, u32) -> fmt::Result,
) -> fmt::Result {
    for y in 0..symbol.width() {
        let mut x = 0;
        while x < symbol.width() {
            if symbol.is_dark(x, y) != Some(true) {
                x += 1;
                continue;
            }
            let start = x;
            while symbol.is_dark(x, y) == Some(true) {
                x += 1;
            }
            write(start as u32 + margin, y as u32 + margin, (x - start) as u32)?;
        }
    }
    Ok(())
}

/// Rendered QR output, with its format and owned bytes.
#[derive(Debug)]
pub struct RenderedCode {
    format: Format,
    bytes: Vec<u8>,
}

impl RenderedCode {
    /// Returns the render format.
    #[must_use]
    pub const fn format(&self) -> Format {
        self.format
    }

    /// Returns the MIME type for HTTP and attachments.
    #[must_use]
    pub const fn content_type(&self) -> &'static str {
        self.format.content_type()
    }

    /// Returns the encoded image bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Returns inline SVG markup for SVG output.
    #[must_use]
    pub fn as_svg(&self) -> Option<&str> {
        if self.format == Format::Svg {
            std::str::from_utf8(&self.bytes).ok()
        } else {
            None
        }
    }

    /// Returns ownership of the encoded image bytes.
    #[must_use]
    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }

    /// Writes the output to a caller-supplied path, like PHP's `generate($text, $filename)`.
    pub fn write_to(&self, path: impl AsRef<Path>) -> io::Result<()> {
        std::fs::write(path, &self.bytes)
    }
}
