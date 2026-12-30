//! Only static, self-contained vector geometry and bounded PNGs are accepted.
use crate::language::UiError;
use resvg::{
    tiny_skia,
    usvg::{self, roxmltree},
};
use std::{
    fs::File,
    io::{Cursor, Read},
    path::Path,
};

fn invalid() -> UiError {
    UiError::new(
        "Use a PNG or static SVG up to 1 MiB",
        "请选择 1 MiB 以内的 PNG 或静态 SVG",
    )
}

pub(super) fn load(path: &Path) -> Result<Vec<u8>, UiError> {
    let file = File::open(path).map_err(|e| invalid().with_detail(e))?;
    if !file.metadata().is_ok_and(|m| m.is_file()) {
        return Err(invalid());
    }
    let mut bytes = Vec::new();
    file.take(1_048_577)
        .read_to_end(&mut bytes)
        .map_err(|_| invalid())?;
    if bytes.len() > 1_048_576 {
        return Err(invalid());
    }
    let pixels = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        png(&bytes)?
    } else {
        svg(&bytes)?
    };
    if !pixels.chunks_exact(4).any(|p| p[3] != 0) {
        return Err(invalid());
    }
    Ok(pixels)
}

fn png(bytes: &[u8]) -> Result<Vec<u8>, UiError> {
    let mut reader = image::ImageReader::with_format(Cursor::new(bytes), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(2048);
    limits.max_image_height = Some(2048);
    limits.max_alloc = Some(32 * 1024 * 1024);
    reader.limits(limits);
    let mut rgba = reader.decode().map_err(|_| invalid())?.to_rgba8();
    for p in rgba.pixels_mut() {
        let alpha = u16::from(p[3]);
        for c in &mut p.0[..3] {
            *c = ((u16::from(*c) * alpha + 127) / 255) as u8;
        }
    }
    let icon = image::DynamicImage::ImageRgba8(rgba)
        .resize(32, 32, image::imageops::FilterType::Triangle)
        .into_rgba8();
    let mut out = image::RgbaImage::new(32, 32);
    image::imageops::replace(
        &mut out,
        &icon,
        i64::from((32 - icon.width()) / 2),
        i64::from((32 - icon.height()) / 2),
    );
    Ok(out.into_raw())
}

fn svg(bytes: &[u8]) -> Result<Vec<u8>, UiError> {
    let text = std::str::from_utf8(bytes).map_err(|_| invalid())?;
    let doc = roxmltree::Document::parse_with_options(
        text,
        roxmltree::ParsingOptions {
            allow_dtd: false,
            nodes_limit: 4096,
        },
    )
    .map_err(|_| invalid())?;
    // Avoid recursive references, embedded files and large off-screen effects.
    for node in doc.descendants().filter(|n| n.is_element()) {
        if node.ancestors().take(65).count() > 64
            || matches!(
                node.tag_name().name(),
                "image"
                    | "use"
                    | "script"
                    | "foreignObject"
                    | "filter"
                    | "pattern"
                    | "marker"
                    | "text"
            )
            || node
                .attributes()
                .any(|a| a.name() == "href" && !a.value().starts_with('#'))
        {
            return Err(invalid());
        }
    }
    let options = usvg::Options {
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _| None),
            resolve_string: Box::new(|_, _| None),
        },
        ..Default::default()
    };
    let tree = usvg::Tree::from_xmltree(&doc, &options).map_err(|_| invalid())?;
    let size = tree.size();
    let scale = 32. / size.width().max(size.height());
    if !scale.is_finite() {
        return Err(invalid());
    }
    let transform = tiny_skia::Transform::from_scale(scale, scale).post_translate(
        (32. - size.width() * scale) / 2.,
        (32. - size.height() * scale) / 2.,
    );
    let mut pixels = tiny_skia::Pixmap::new(32, 32).unwrap();
    resvg::render(&tree, transform, &mut pixels.as_mut());
    Ok(pixels.take())
}
