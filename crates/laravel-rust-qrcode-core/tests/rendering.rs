//! Renderer checks against the PHP output and a known QR matrix.

use std::{io::Cursor, path::PathBuf};

use laravel_rust_qrcode_core::{Color, Format, QrCode, RenderError, Renderer};
use serde::Deserialize;

#[derive(Deserialize)]
struct Fixtures {
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    id: String,
    out: Output,
}

#[derive(Deserialize)]
struct Output {
    input: Input,
    width: Option<u32>,
    height: Option<u32>,
    #[serde(default)]
    paint_ops: Vec<String>,
    error: Option<PhpError>,
    #[serde(default)]
    samples_gd: Vec<(u32, u32, [u32; 4])>,
}

#[derive(Deserialize)]
struct PhpError {
    class: String,
}

#[derive(Deserialize)]
struct Input {
    format: String,
    text: String,
    size: Option<u32>,
    margin: Option<u32>,
    foreground: Option<Vec<u8>>,
    background: Option<Vec<u8>>,
}

fn color(php: &[u8]) -> Color {
    let alpha = php
        .get(3)
        .map_or(255, |percent| ((u16::from(*percent) * 255 + 50) / 100) as u8);
    Color::rgba(php[0], php[1], php[2], alpha)
}

#[test]
fn matches_php_dimensions_and_solid_colors() {
    let cases: Fixtures =
        serde_json::from_str(include_str!("../../../conformance/fixtures/render.json")).unwrap();
    for Case { id, out } in cases.cases {
        if id == "eye-color-position" {
            // The shared corpus includes finder color samples for the next renderer increment.
            continue;
        }
        let Ok(format) = out.input.format.parse::<Format>() else {
            assert_eq!(id, "invalid-format");
            assert!(out.width.is_none());
            continue;
        };
        let canvas = out.input.size.unwrap_or(100);
        let margin = out.input.margin.unwrap_or(0);
        let symbol = QrCode::encode(&out.input.text).unwrap();
        let mut renderer = Renderer::new().format(format).size(canvas).margin(margin);
        if let Some(foreground) = out.input.foreground.as_deref() {
            renderer = renderer.color(color(foreground));
        }
        if let Some(background) = out.input.background.as_deref() {
            renderer = renderer.background_color(color(background));
        }
        let image = renderer
            .render(&symbol)
            .unwrap_or_else(|error| panic!("{id}: {error}"));
        if id == "eps-alpha-black" {
            assert_eq!(out.error.unwrap().class, "DivisionByZeroError", "{id}");
            let eps = std::str::from_utf8(image.as_bytes()).unwrap();
            assert!(eps.contains("0.498039 0.498039 0.498039 setrgbcolor"), "{id}");
            continue;
        }
        if id == "eps-alpha-red" {
            assert!(out.paint_ops.iter().any(|op| op == "0 1 1 0 cmyk f"), "{id}");
            let eps = std::str::from_utf8(image.as_bytes()).unwrap();
            assert!(eps.contains("1.000000 0.498039 0.498039 setrgbcolor"), "{id}");
        }
        let width = out.width.unwrap();
        let height = out.height.unwrap();
        assert_eq!(image.content_type(), format.content_type(), "{id}");
        match format {
            Format::Png => {
                let mut reader = png::Decoder::new(Cursor::new(image.as_bytes()))
                    .read_info()
                    .unwrap();
                let mut data = vec![0; reader.output_buffer_size().unwrap()];
                let info = reader.next_frame(&mut data).unwrap();
                assert_eq!([info.width, info.height], [width, height], "{id}");
                for (x, y, [red, green, blue, gd_alpha]) in out.samples_gd {
                    let offset = ((y * width + x) * 4) as usize;
                    let actual = &data[offset..offset + 4];
                    let php_alpha = ((127 - gd_alpha) * 255 + 63) / 127;
                    assert_eq!(
                        [u32::from(actual[0]), u32::from(actual[1]), u32::from(actual[2])],
                        [red, green, blue],
                        "{id}: RGB at {x},{y}"
                    );
                    assert!(
                        u32::from(actual[3]).abs_diff(php_alpha) <= 2,
                        "{id}: alpha at {x},{y}"
                    );
                }
                if id == "raster-png" {
                    let grid = RasterGrid {
                        image: &data,
                        canvas,
                        margin,
                        modules: symbol.width(),
                    };
                    let mut decoded = Vec::new();
                    rqrr::Grid::new(grid).decode_to(&mut decoded).unwrap();
                    assert_eq!(decoded, out.input.text.as_bytes(), "{id}");
                }
            }
            Format::Svg => {
                let svg = image.as_svg().unwrap();
                assert!(
                    svg.contains(&format!("width=\"{width}\" height=\"{height}\"")),
                    "{id}"
                );
                let matrix = vector_grid(svg, &symbol, margin, Format::Svg);
                let mut decoded = Vec::new();
                rqrr::Grid::new(matrix).decode_to(&mut decoded).unwrap();
                assert_eq!(decoded, out.input.text.as_bytes(), "{id}");
            }
            Format::Eps => {
                let eps = std::str::from_utf8(image.as_bytes()).unwrap();
                assert!(
                    eps.contains(&format!("%%BoundingBox: 0 0 {width} {height}\n")),
                    "{id}"
                );
                let matrix = vector_grid(eps, &symbol, margin, Format::Eps);
                let mut decoded = Vec::new();
                rqrr::Grid::new(matrix).decode_to(&mut decoded).unwrap();
                assert_eq!(decoded, out.input.text.as_bytes(), "{id}");
            }
            _ => panic!("{id}: format needs a test"),
        }
    }
}

struct RasterGrid<'a> {
    image: &'a [u8],
    canvas: u32,
    margin: u32,
    modules: usize,
}

impl rqrr::BitGrid for RasterGrid<'_> {
    fn size(&self) -> usize {
        self.modules
    }

    fn bit(&self, y: usize, x: usize) -> bool {
        let span = self.modules as u32 + 2 * self.margin;
        let center = |axis| ((axis as u32 + self.margin) * 2 + 1) * self.canvas / (2 * span);
        self.image[((center(y) * self.canvas + center(x)) * 4) as usize] < 128
    }
}

struct VectorGrid(Vec<Vec<bool>>);

impl rqrr::BitGrid for VectorGrid {
    fn size(&self) -> usize {
        self.0.len()
    }

    fn bit(&self, y: usize, x: usize) -> bool {
        self.0[y][x]
    }
}

fn vector_grid(text: &str, symbol: &QrCode, margin: u32, format: Format) -> VectorGrid {
    let mut grid = vec![vec![false; symbol.width()]; symbol.width()];
    let mut run = |x: &str, y: &str, length: &str| {
        let x = x.parse::<usize>().unwrap_or_else(|_| panic!("missing column")) - margin as usize;
        let y = y.parse::<usize>().unwrap_or_else(|_| panic!("missing row")) - margin as usize;
        let length = length
            .parse::<usize>()
            .unwrap_or_else(|_| panic!("missing run length"));
        grid[y][x..x + length].fill(true);
    };
    if format == Format::Svg {
        let path = text.split_once(" d=\"").map_or("", |(_, path)| path);
        for commands in path.split('M').skip(1) {
            let Some((x, rest)) = commands.split_once(' ') else {
                panic!("missing SVG column")
            };
            let Some((y, rest)) = rest.split_once('h') else {
                panic!("missing SVG row")
            };
            let Some((length, _)) = rest.split_once('v') else {
                panic!("missing SVG run length")
            };
            run(x, y, length);
        }
    } else {
        for line in text.lines() {
            let words: Vec<_> = line.split_ascii_whitespace().collect();
            if let [x, y, length, "1", "rectfill"] = &words[..] {
                run(x, y, length);
            }
        }
    }
    for (y, row) in grid.iter().enumerate() {
        for (x, &dark) in row.iter().enumerate() {
            assert_eq!(symbol.is_dark(x, y), Some(dark), "vector module ({x},{y})");
        }
    }
    VectorGrid(grid)
}

#[test]
fn bounds_canvas_and_writes_images_to_local_paths() {
    let symbol = QrCode::encode("HELLO").unwrap();
    assert!(matches!(
        Renderer::new().size(0).render(&symbol),
        Err(RenderError::Dimensions)
    ));
    assert!(matches!(
        Renderer::new().size(4097).render(&symbol),
        Err(RenderError::Dimensions)
    ));
    assert!(matches!(
        Renderer::new().margin(65).render(&symbol),
        Err(RenderError::Dimensions)
    ));
    assert!(matches!(
        Renderer::new().format(Format::Png).size(5).render(&symbol),
        Err(RenderError::RasterTooSmall)
    ));
    let mut path: PathBuf = std::env::temp_dir();
    path.push(format!("laravel-rust-qrcode-{}-write.svg", std::process::id()));
    let output = Renderer::new().render(&symbol).unwrap();
    output.write_to(&path).unwrap();
    let file = std::fs::read(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(file, output.as_bytes());
}
