//! Every PNG CADCraft reads or writes, on `rusty_png` (Remade With Rust): exports and plot
//! previews, screenshots, the app icon.

use std::io::Cursor;

/// Straight (not premultiplied) 8-bit RGBA pixels, row by row.
pub struct Rgba8 {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// Decode a PNG of any colour type and bit depth to straight 8-bit RGBA (16-bit samples keep their
/// high byte).
pub fn decode_rgba8(bytes: &[u8]) -> Result<Rgba8, String> {
    let mut dec = rusty_png::Decoder::new(Cursor::new(bytes));
    dec.set_transformations(rusty_png::Transformations::normalize_to_color8() | rusty_png::Transformations::ALPHA);
    let mut reader = dec.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let out = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    buf.truncate(out.buffer_size());
    let pixels = match out.color_type {
        rusty_png::ColorType::Rgba => buf,
        rusty_png::ColorType::GrayscaleAlpha => buf.as_chunks::<2>().0.iter().flat_map(|&[g, a]| [g, g, g, a]).collect(),
        other => return Err(format!("PNG decoded to {other:?}, expected RGBA")),
    };
    Ok(Rgba8 { width: out.width, height: out.height, pixels })
}

/// Encode straight 8-bit RGBA with the encoder's default settings. These are the bytes the
/// earlier `tiny_skia::Pixmap::encode_png` wrote (image-png 0.17 with defaults, of which
/// `rusty_png` is the fork).
pub fn encode_rgba8(width: u32, height: u32, pixels: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    {
        let mut enc = rusty_png::Encoder::new(&mut out, width, height);
        enc.set_color(rusty_png::ColorType::Rgba);
        enc.set_depth(rusty_png::BitDepth::Eight);
        let mut writer = enc.write_header().map_err(|e| e.to_string())?;
        writer.write_image_data(pixels).map_err(|e| e.to_string())?;
        writer.finish().map_err(|e| e.to_string())?;
    }
    Ok(out)
}

/// Encode a rendered (premultiplied) pixmap: PNG stores straight alpha, so demultiply first.
pub fn encode_pixmap(pm: &rusty_raster::Pixmap) -> Result<Vec<u8>, String> {
    let mut pixels = Vec::with_capacity(pm.data().len());
    for p in pm.pixels() {
        let c = p.demultiply();
        pixels.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
    }
    encode_rgba8(pm.width(), pm.height(), &pixels)
}

/// Decode a PNG into a (premultiplied) pixmap, as `tiny_skia::Pixmap::decode_png` did.
pub fn decode_pixmap(bytes: &[u8]) -> Result<rusty_raster::Pixmap, String> {
    let img = decode_rgba8(bytes)?;
    let mut pm = rusty_raster::Pixmap::new(img.width, img.height).ok_or("the PNG is empty or too large")?;
    for (dst, &[r, g, b, a]) in pm.pixels_mut().zip(img.pixels.as_chunks::<4>().0) {
        let c = rusty_raster::ColorU8::from_rgba(r, g, b, a).premultiply();
        *dst = [c.red(), c.green(), c.blue(), c.alpha()];
    }
    Ok(pm)
}
