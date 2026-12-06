//! Register QR code helpers and the `<x-qrcode />` component with Oxblade.

use std::{fmt, sync::Arc};

use oxblade::{
    engine::EnvironmentBuilder,
    error::{Error, ErrorKind, Result},
    extend::{ComponentContext, Output},
    loader::Loader,
    value::Value,
};

use crate::{Color, Generator, template_generator};

/// Registers Blade's `qrcode(text, size?, margin?)`, `qrcode_png(text, size?, margin?)`,
/// and `<x-qrcode />`. Like PHP's `Generator::generate`, these render a QR code from text.
/// The helpers and component always encode the payload as UTF-8.
///
/// ```
/// use laravel_rust_qrcode::blade;
/// use oxblade::{engine::Environment, loader::MemoryLoader, value::ValueMap};
///
/// let builder = Environment::builder(MemoryLoader::new());
/// let blade = blade::register(builder).build();
/// let html = blade.render_str(r#"<x-qrcode data="https://example.test/" margin="4" />"#, ValueMap::new())?;
/// assert!(html.starts_with("<svg "));
/// # Ok::<(), oxblade::error::Error>(())
/// ```
pub fn register<L: Loader>(builder: EnvironmentBuilder<L>) -> EnvironmentBuilder<L> {
    builder
        .helper(
            "qrcode",
            Arc::new(|args| {
                let (generator, text) = helper_arguments(args)?;
                render_svg(&generator, text).map(Value::html)
            }),
        )
        .helper(
            "qrcode_png",
            Arc::new(|args| {
                let (generator, text) = helper_arguments(args)?;
                generator
                    .png_data_uri(text)
                    .map(Value::string)
                    .map_err(render_error)
            }),
        )
        .component(QrCodeComponent::OXBLADE_COMPONENT)
}

fn helper_arguments<'a>(args: &'a [Value<'_>]) -> Result<(Generator, &'a str)> {
    let (text, size, margin) = match args {
        [text] => (text, None, None),
        [text, size] => (text, Some(size), None),
        [text, size, margin] => (text, Some(size), Some(margin)),
        _ => return Err(render_error("expected QR text, optional size and margin")),
    };
    let text = match text {
        // An HTML-marked value is still only text to encode, never markup to emit.
        Value::Html(text) => Some(text.as_ref()),
        text => text.as_str(),
    }
    .ok_or_else(|| render_error("QR text must be a string"))?;
    let size = dimension(size, "size")?;
    let margin = dimension(margin, "margin")?;
    Ok((template_generator(size, margin), text))
}

fn dimension(value: Option<&Value<'_>>, prop: &str) -> Result<Option<u32>> {
    let invalid = || render_error(format!("QR {prop} must be an unsigned integer"));
    match value.map(Value::scalar) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Int(number)) => u32::try_from(number).map(Some).map_err(|_| invalid()),
        // MiniJinja's u32 argument conversion also accepts booleans and whole floats.
        Some(Value::Bool(value)) => Ok(Some(u32::from(value))),
        Some(Value::Float(number))
            if (0.0..=f64::from(u32::MAX)).contains(&number) && number.fract() == 0.0 =>
        {
            Ok(Some(number as u32))
        }
        _ => Err(invalid()),
    }
}

fn render_svg(generator: &Generator, text: &str) -> Result<String> {
    let output = generator.generate(text).map_err(render_error)?;
    output
        .as_svg()
        .map(str::to_owned)
        .ok_or_else(|| render_error("expected SVG"))
}

fn render_error(error: impl fmt::Display) -> Error {
    Error::new(ErrorKind::Render, error.to_string(), None)
}

#[derive(serde::Deserialize, oxblade::Shape)]
struct QrCodeComponent {
    data: Option<String>,
    value: Option<String>,
    size: Option<u32>,
    margin: Option<u32>,
    error_correction: Option<String>,
    foreground: Option<String>,
    background: Option<String>,
}

#[oxblade::component("qrcode")]
impl QrCodeComponent {
    fn render(&self, _: &ComponentContext<'_, '_>, out: &mut Output) -> Result<()> {
        let text = match (self.data.as_deref(), self.value.as_deref()) {
            (Some(text), None) | (None, Some(text)) => text,
            _ => return Err(render_error("x-qrcode requires exactly one of data or value")),
        };
        let mut generator = template_generator(self.size, self.margin);
        if let Some(level) = &self.error_correction {
            generator = generator.error_correction(
                level
                    .parse()
                    .map_err(|_| render_error("QR error correction must be L, M, Q or H"))?,
            );
        }
        if let Some(foreground) = &self.foreground {
            generator = generator.color(color(foreground, "foreground")?);
        }
        if let Some(background) = &self.background {
            generator = generator.background_color(color(background, "background")?);
        }
        // Only renderer output is written as markup. Do not copy component attributes.
        out.raw(&render_svg(&generator, text)?)
    }
}

fn color(text: &str, prop: &str) -> Result<Color> {
    let invalid = || render_error(format!("QR {prop} must be a #RRGGBB color"));
    let hex = text
        .strip_prefix('#')
        .filter(|hex| hex.len() == 6 && hex.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .ok_or_else(invalid)?;
    let [_, red, green, blue] = u32::from_str_radix(hex, 16).map_err(|_| invalid())?.to_be_bytes();
    Ok(Color::rgb(red, green, blue))
}
