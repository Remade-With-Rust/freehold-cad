//! Raster image files decoded to pixels (IMAGEATTACH): PNG, JPEG, BMP and TIFF, the format taken
//! from the content. Files are hostile input: the size is read from the header and checked
//! before any pixel is decoded.
//!
//! PNG is read and written with `rusty_png` and JPEG read with `rusty_jpeg` (Remade With Rust);
//! `image` keeps BMP and TIFF, which have no house codec yet.

use std::io::Cursor;

use cadcraft_doc::Raster;
use image::ImageFormat;

use crate::{IoError, Result};

/// Largest image file read (bytes).
pub const MAX_IMAGE_BYTES: usize = 256 << 20;
/// Most pixels decoded per image (four bytes each in memory).
pub const MAX_IMAGE_PIXELS: u64 = 128_000_000;

fn bad(e: impl std::fmt::Display) -> IoError {
    IoError::Format(format!("image: {e}"))
}

/// The format of an image file small enough to read, from its first bytes, not its name.
fn format(bytes: &[u8]) -> Result<ImageFormat> {
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(bad(format!("the file is larger than {} MB", MAX_IMAGE_BYTES >> 20)));
    }
    match image::guess_format(bytes) {
        Ok(f @ (ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::Bmp | ImageFormat::Tiff)) => Ok(f),
        _ => Err(bad("not a PNG, JPEG, BMP or TIFF file")),
    }
}

/// A reader over a BMP or TIFF file.
fn reader(bytes: &[u8], format: ImageFormat) -> image::ImageReader<Cursor<&[u8]>> {
    let mut file = image::ImageReader::new(Cursor::new(bytes));
    file.set_format(format);
    file
}

/// The width and height in pixels of the image in `bytes`, read from its header.
pub fn probe(bytes: &[u8]) -> Result<(u32, u32)> {
    let (width, height) = match format(bytes)? {
        ImageFormat::Png => {
            let mut dec = rusty_png::Decoder::new(Cursor::new(bytes));
            let info = dec.read_header_info().map_err(bad)?;
            (info.width, info.height)
        }
        ImageFormat::Jpeg => {
            let mut dec = rusty_jpeg::decode::Decoder::new(bytes);
            dec.read_info().map_err(bad)?;
            let info = dec.info().ok_or_else(|| bad("a JPEG without a frame"))?;
            (u32::from(info.width), u32::from(info.height))
        }
        f => reader(bytes, f).into_dimensions().map_err(bad)?,
    };
    if width == 0 || height == 0 {
        return Err(bad("the image is empty"));
    }
    if u64::from(width).saturating_mul(u64::from(height)) > MAX_IMAGE_PIXELS {
        return Err(bad(format!("{width} x {height} pixels is more than {} megapixels", MAX_IMAGE_PIXELS / 1_000_000)));
    }
    Ok((width, height))
}

/// Decode the image in `bytes`.
pub fn decode(bytes: &[u8]) -> Result<Raster> {
    // The size is checked first, from the header alone.
    let (width, height) = probe(bytes)?;
    let max_alloc = decode_budget(width, height);
    let (w, h, rgba) = match format(bytes)? {
        ImageFormat::Png => decode_png(bytes, max_alloc)?,
        ImageFormat::Jpeg => decode_jpeg(bytes, max_alloc)?,
        f => {
            let mut file = reader(bytes, f);
            let mut limits = image::Limits::default();
            limits.max_image_width = Some(width);
            limits.max_image_height = Some(height);
            limits.max_alloc = Some(max_alloc);
            file.limits(limits);
            let pixels = file.decode().map_err(bad)?.into_rgba8();
            (pixels.width(), pixels.height(), pixels.into_raw())
        }
    };
    if (w, h) != (width, height) {
        return Err(bad("the image's size changed while it was read"));
    }
    Raster::new(w, h, rgba).ok_or_else(|| bad("the image is empty"))
}

/// What the decoder may allocate for an image of this size: the pixels themselves (up to 16
/// bytes each before they become 8-bit RGBA) and its own working buffers.
fn decode_budget(width: u32, height: u32) -> u64 {
    let pixels = u64::from(width).saturating_mul(u64::from(height));
    pixels.saturating_mul(16).saturating_add(64 << 20)
}

/// 16-bit to 8-bit as `image` converts it: rounded, not truncated.
fn eight(hi: u8, lo: u8) -> u8 {
    ((u32::from(u16::from_be_bytes([hi, lo])) + 128) / 257) as u8
}

/// A PNG of any colour type and depth as straight 8-bit RGBA.
fn decode_png(bytes: &[u8], max_alloc: u64) -> Result<(u32, u32, Vec<u8>)> {
    use rusty_png::{BitDepth, ColorType};
    let limits = rusty_png::Limits { bytes: usize::try_from(max_alloc).unwrap_or(usize::MAX) };
    let mut dec = rusty_png::Decoder::new_with_limits(Cursor::new(bytes), limits);
    dec.set_transformations(rusty_png::Transformations::EXPAND);
    let mut reader = dec.read_info().map_err(bad)?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let out = reader.next_frame(&mut buf).map_err(bad)?;
    buf.truncate(out.buffer_size());
    let sixteen = out.bit_depth == BitDepth::Sixteen;
    let channels = match out.color_type {
        ColorType::Grayscale => 1,
        ColorType::GrayscaleAlpha => 2,
        ColorType::Rgb => 3,
        ColorType::Rgba => 4,
        other => return Err(bad(format!("unsupported PNG colour type {other:?}"))),
    };
    // Samples to 8 bits, then channels to RGBA.
    let samples: Vec<u8> = if sixteen { buf.as_chunks::<2>().0.iter().map(|&[hi, lo]| eight(hi, lo)).collect() } else { buf };
    let rgba = match channels {
        4 => samples,
        3 => samples.as_chunks::<3>().0.iter().flat_map(|&[r, g, b]| [r, g, b, 255]).collect(),
        2 => samples.as_chunks::<2>().0.iter().flat_map(|&[g, a]| [g, g, g, a]).collect(),
        _ => samples.iter().flat_map(|&g| [g, g, g, 255]).collect(),
    };
    Ok((out.width, out.height, rgba))
}

/// A JPEG as straight 8-bit RGBA: grey, colour (YCbCr, RGB) and CMYK. Like `image`, a file cut
/// short (often only its end-of-image marker is missing) still opens.
fn decode_jpeg(bytes: &[u8], max_alloc: u64) -> Result<(u32, u32, Vec<u8>)> {
    use rusty_jpeg::decode::{Decoder, Error, ImageInfo, PixelFormat};
    let run = |bytes: &[u8]| -> std::result::Result<(Vec<u8>, ImageInfo), Error> {
        let mut dec = Decoder::new(bytes);
        dec.read_info()?;
        dec.set_max_decoding_buffer_size(usize::try_from(max_alloc).unwrap_or(usize::MAX));
        let pixels = dec.decode()?;
        let info = dec.info().ok_or_else(|| Error::Format("JPEG without a frame".into()))?;
        Ok((pixels, info))
    };
    let (pixels, info) = match run(bytes) {
        Err(Error::UnexpectedEof) => {
            let mut padded = Vec::with_capacity(bytes.len() + 2);
            padded.extend_from_slice(bytes);
            padded.extend_from_slice(&[0xFF, 0xD9]);
            run(&padded)
        }
        other => other,
    }
    .map_err(bad)?;
    let rgba = match info.pixel_format {
        PixelFormat::L8 => pixels.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        PixelFormat::L16 => pixels
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|&c| {
                let [hi, lo] = u16::from_ne_bytes(c).to_be_bytes();
                let g = eight(hi, lo);
                [g, g, g, 255]
            })
            .collect(),
        PixelFormat::RGB24 => pixels.as_chunks::<3>().0.iter().flat_map(|&[r, g, b]| [r, g, b, 255]).collect(),
        PixelFormat::CMYK32 => pixels
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|&[c, m, y, k]| {
                // Ink amounts (0 = no ink), converted naively, without an ICC profile.
                let k = 255 - u32::from(k);
                let f = |ink: u8| ((255 - u32::from(ink)) * k / 255) as u8;
                [f(c), f(m), f(y), 255]
            })
            .collect(),
    };
    Ok((u32::from(info.width), u32::from(info.height), rgba))
}

/// `raster` as a PNG file, with the settings `image` 0.25 used by default (fast deflate, adaptive
/// filter).
pub fn encode_png(raster: &Raster) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut enc = rusty_png::Encoder::new(&mut out, raster.width(), raster.height());
        enc.set_color(rusty_png::ColorType::Rgba);
        enc.set_depth(rusty_png::BitDepth::Eight);
        enc.set_compression(rusty_png::Compression::Fast);
        enc.set_adaptive_filter(rusty_png::AdaptiveFilterType::Adaptive);
        let mut writer = enc.write_header().map_err(bad)?;
        writer.write_image_data(raster.rgba()).map_err(bad)?;
        writer.finish().map_err(bad)?;
    }
    Ok(out)
}
