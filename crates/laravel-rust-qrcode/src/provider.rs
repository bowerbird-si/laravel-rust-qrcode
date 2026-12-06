use laravel::{container::Registrar, foundation::ServiceProvider};

use crate::Generator;

/// Constructs fresh generators for dependency injection.
#[derive(Clone, Copy, Debug, Default)]
pub struct QrCodeFactory;

impl QrCodeFactory {
    /// Returns a generator with independent PHP-compatible defaults.
    #[must_use]
    pub fn builder(self) -> Generator {
        Generator::new()
    }
}

/// Registers the generator factory and the enabled template extensions.
///
/// The `minijinja` feature adds the MiniJinja helpers. With `oxblade` enabled,
/// the Blade helpers and component are installed when the app boots with
/// `oxblade_laravel::BladeServiceProvider`.
///
/// This is the Laravel for Rust equivalent of PHP's `QrCodeServiceProvider`.
#[derive(Clone, Copy, Debug, Default)]
pub struct QrCodeServiceProvider;

impl ServiceProvider for QrCodeServiceProvider {
    #[cfg(feature = "oxblade")]
    fn config(&self, config: &mut laravel::config::Config, _: &laravel::config::Env) {
        oxblade_laravel::try_register_blade_extensions(config, |builder, _| {
            Ok(crate::blade::register(builder))
        });
    }

    fn register(&self, application: &mut Registrar) {
        application.instance(QrCodeFactory);

        #[cfg(feature = "minijinja")]
        add_template_functions(application.views());
    }
}

/// Adds `qrcode(text, size?, margin?)` and `qrcode_png(text, size?, margin?)`
/// to a MiniJinja-enabled Laravel view configuration.
///
/// The SVG function emits markup constructed entirely by the renderer. The PNG function
/// returns a data URI.
#[cfg(feature = "minijinja")]
pub fn add_template_functions(views: &mut laravel::view::ViewConfig) {
    use laravel::view::minijinja::{Error, ErrorKind, Value};

    use crate::template_generator;

    fn generation_error(error: crate::Error) -> Error {
        Error::new(ErrorKind::InvalidOperation, error.to_string())
    }

    views.minijinja(|environment| {
        environment.add_function(
            "qrcode",
            |text: &str, size: Option<u32>, margin: Option<u32>| -> Result<Value, Error> {
                let image = template_generator(size, margin)
                    .generate(text)
                    .map_err(generation_error)?;
                let svg = image
                    .as_svg()
                    .ok_or_else(|| Error::new(ErrorKind::InvalidOperation, "expected SVG"))?;
                Ok(Value::from_safe_string(svg.to_owned()))
            },
        );
        environment.add_function(
            "qrcode_png",
            |text: &str, size: Option<u32>, margin: Option<u32>| -> Result<String, Error> {
                template_generator(size, margin)
                    .png_data_uri(text)
                    .map_err(generation_error)
            },
        );
    });
}
