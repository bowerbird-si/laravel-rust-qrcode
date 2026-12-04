//! Laravel route, container and view integration.

use laravel::{Application, container::Inject, http::Response, testing::MakesHttpRequests};
use laravel_rust_qrcode::{Format, Generator, QrCodeFactory, QrCodeServiceProvider};

async fn image(factory: Inject<QrCodeFactory>) -> laravel::Result<Response> {
    Ok(factory
        .builder()
        .format(Format::Png)
        .size(174)
        .margin(4)
        .response("https://example.test/")?)
}

fn app() -> Application {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    Application::configure()
        .for_testing(root)
        .with_providers(|providers| {
            providers.add(QrCodeServiceProvider);
        })
        .with_routing(|routing, _| {
            routing.routes(|route| {
                route.get("/code.png", image);
                #[cfg(feature = "minijinja")]
                route.get("/code", || async {
                    laravel::view::view(
                        "code",
                        std::collections::BTreeMap::from([("payload", "<script>é</script>")]),
                    )
                });
            });
        })
        .create()
}

#[tokio::test]
async fn provider_supplies_an_independent_builder_and_png_route() {
    let app = app();
    let factory = app.resolve::<QrCodeFactory>().await;
    let custom = factory
        .builder()
        .size(174)
        .format(Format::Png)
        .generate("test")
        .unwrap();
    let default = factory.builder().generate("test").unwrap();
    assert_eq!(custom.format(), Format::Png);
    assert_eq!(default.format(), Format::Svg);
    assert!(default.as_svg().unwrap().contains("width=\"100\""));
    app.get("/code.png")
        .await
        .assert_ok()
        .assert_header("content-type", "image/png");
}

#[cfg(feature = "minijinja")]
#[tokio::test]
async fn template_emits_safe_svg_and_a_scannable_png() {
    use base64::{Engine as _, engine::general_purpose::STANDARD};

    let result = app().get("/code").await;
    result.assert_ok();
    let html = result.text();
    assert!(html.contains("<svg xmlns="), "{html}");
    assert!(!html.contains("<script>"), "{html}");
    let (_, attribute) = html.split_once("src=\"").unwrap();
    // MiniJinja escapes slash in HTML attributes. Browsers resolve it before reading the image URI.
    let uri = attribute.split_once('"').unwrap().0.replace("&#x2f;", "/");
    let bytes = STANDARD
        .decode(uri.strip_prefix("data:image/png;base64,").unwrap())
        .unwrap();
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    reader.next_frame(&mut pixels).unwrap();
    let mut decoded = Vec::new();
    let modules = laravel_rust_qrcode::Encoder::new()
        .encoding(laravel_rust_qrcode::Encoding::Utf8)
        .encode("<script>é</script>")
        .unwrap()
        .width();
    rqrr::Grid::new(TemplateRaster {
        pixels: &pixels,
        modules,
    })
    .decode_to(&mut decoded)
    .unwrap();
    assert_eq!(decoded, "<script>é</script>".as_bytes());
}

#[cfg(feature = "minijinja")]
struct TemplateRaster<'a> {
    pixels: &'a [u8],
    modules: usize,
}

#[cfg(feature = "minijinja")]
impl rqrr::BitGrid for TemplateRaster<'_> {
    fn size(&self) -> usize {
        self.modules
    }

    fn bit(&self, y: usize, x: usize) -> bool {
        let center = |axis| ((axis + 4) * 2 + 1) * 174 / (2 * (self.modules + 8));
        self.pixels[(center(y) * 174 + center(x)) * 4] < 128
    }
}

#[test]
fn explicit_writer_accepts_a_fixed_version_and_renderer() {
    use laravel_rust_qrcode::{Encoder, Renderer};

    let output = Generator::new()
        .with_encoder(Encoder::new().version(2))
        .with_renderer(Renderer::new().size(132).margin(4))
        .generate("HELLO")
        .unwrap();
    assert!(output.as_svg().unwrap().contains("viewBox=\"0 0 33 33\""));
}
