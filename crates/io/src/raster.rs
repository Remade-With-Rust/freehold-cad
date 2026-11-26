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
            let info = jpeg_takes(&dec).map_err(bad)?;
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

/// The header of a JPEG this reader takes, once `read_info` has succeeded: the layouts rusty_jpeg
/// 0.4.7 decoded, plus arithmetic coding at 8 bits. Samples wider than 8 bits stay where 0.4.7 left
/// them: lossless grey is read (`L16`, unscaled, as before); 12-bit DCT, wide lossless colour and
/// two-component lossless are refused, as before (0.4.14 decodes them to 16-bit samples, which
/// `decode_jpeg` would misread as 8-bit).
fn jpeg_takes(dec: &rusty_jpeg::decode::Decoder<&[u8]>) -> std::result::Result<rusty_jpeg::decode::ImageInfo, rusty_jpeg::decode::Error> {
    use rusty_jpeg::decode::{CodingProcess, Error, UnsupportedFeature};
    let frame = dec.frame_header().ok_or_else(|| Error::Format("a JPEG without a frame".into()))?;
    if frame.precision > 8 && (frame.coding_process != CodingProcess::Lossless || frame.components != 1) {
        return Err(Error::Unsupported(UnsupportedFeature::SamplePrecision(frame.precision)));
    }
    dec.info().ok_or(Error::Unsupported(UnsupportedFeature::ComponentCount(frame.components)))
}

/// rusty_jpeg 0.4.9 and later recover every damaged stream, as libjpeg-turbo does, and list what
/// they repaired. This reader keeps what it opened with 0.4.7: a file cut short still opens (0.4.7
/// with the end-of-image retry below), and so does a scan that ends early or stray bytes between
/// segments (0.4.7 read past both without a word). Anything else, a bad Huffman or arithmetic code,
/// restart markers out of step or a component with no scan at all, refuses the image, as 0.4.7
/// did.
fn jpeg_damage_kept(dec: &rusty_jpeg::decode::Decoder<&[u8]>) -> std::result::Result<(), rusty_jpeg::decode::Error> {
    use rusty_jpeg::decode::{Error, Warning};
    match dec.warnings().iter().find(|w| !matches!(w, Warning::Truncated | Warning::SegmentEndedEarly | Warning::ExtraneousBytes)) {
        Some(w) => Err(Error::Format(format!("damaged JPEG: {w}"))),
        None => Ok(()),
    }
}

/// A JPEG as straight 8-bit RGBA: grey, colour (YCbCr, RGB) and CMYK. Like `image`, a file cut
/// short (often only its end-of-image marker is missing) still opens; other damage refuses it
/// (`jpeg_damage_kept`).
fn decode_jpeg(bytes: &[u8], max_alloc: u64) -> Result<(u32, u32, Vec<u8>)> {
    use rusty_jpeg::decode::{Decoder, Error, ImageInfo, PixelFormat};
    let run = |bytes: &[u8]| -> std::result::Result<(Vec<u8>, ImageInfo), Error> {
        // Not strict: damage is decoded and then judged by `jpeg_damage_kept`.
        let mut dec = Decoder::new(bytes);
        dec.read_info()?;
        jpeg_takes(&dec)?;
        dec.set_max_decoding_buffer_size(usize::try_from(max_alloc).unwrap_or(usize::MAX));
        let pixels = dec.decode()?;
        jpeg_damage_kept(&dec)?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use rusty_jpeg::decode::Warning;

    /// A 64 x 64 colour gradient as JPEG, with a restart marker after every MCU when `restart`.
    fn jpeg(restart: bool) -> Vec<u8> {
        let mut rgb = Vec::new();
        for y in 0..64u32 {
            for x in 0..64u32 {
                rgb.extend_from_slice(&[(x * 4) as u8, (y * 4) as u8, ((x + y) * 2) as u8]);
            }
        }
        let mut out = Vec::new();
        let mut enc = rusty_jpeg::encode::Encoder::new(&mut out, 90);
        if restart {
            enc.set_restart_interval(1);
        }
        enc.encode(&rgb, 64, 64, rusty_jpeg::encode::ColorType::Rgb).unwrap();
        out
    }

    /// Offsets of the first SOS marker and of the first byte of its entropy-coded data.
    fn first_scan(j: &[u8]) -> (usize, usize) {
        let sos = j.windows(2).position(|w| w == [0xFF, 0xDA]).unwrap();
        (sos, sos + 2 + usize::from(u16::from_be_bytes([j[sos + 2], j[sos + 3]])))
    }

    /// What rusty_jpeg says about `data` on its own (it recovers by default).
    fn rusty_warnings(data: &[u8]) -> Vec<Warning> {
        let mut dec = rusty_jpeg::decode::Decoder::new(data);
        dec.decode().expect("rusty_jpeg recovers it");
        dec.warnings().to_vec()
    }

    #[test]
    fn a_jpeg_cut_short_or_with_stray_bytes_still_opens_as_with_rusty_jpeg_0_4_7() {
        let whole = jpeg(false);
        let image = decode(&whole).unwrap();
        assert!(whole.ends_with(&[0xFF, 0xD9]));
        // Only the end-of-image marker missing: the same pixels.
        let no_eoi = &whole[..whole.len() - 2];
        assert!(rusty_warnings(no_eoi).contains(&Warning::Truncated));
        assert_eq!(decode(no_eoi).unwrap().rgba(), image.rgba());
        // Cut in the middle of the scan: opens at full size.
        let (sos, data) = first_scan(&whole);
        let cut = &whole[..data + (whole.len() - data) / 2];
        assert!(rusty_warnings(cut).contains(&Warning::Truncated));
        let picture = decode(cut).unwrap();
        assert_eq!((picture.width(), picture.height()), (64, 64));
        // Bytes between two segments: skipped, the same pixels.
        let stray = [&whole[..sos], &[0x5A; 16][..], &whole[sos..]].concat();
        assert!(rusty_warnings(&stray).contains(&Warning::ExtraneousBytes));
        assert_eq!(decode(&stray).unwrap().rgba(), image.rgba());
    }

    #[test]
    fn a_corrupt_jpeg_is_refused_as_with_rusty_jpeg_0_4_7_though_rusty_jpeg_recovers_it() {
        // Entropy data of all one bits: no Huffman code is all ones.
        let whole = jpeg(false);
        let (_, data) = first_scan(&whole);
        let mut bad_code = whole.clone();
        for i in (data + 8..data + 40).step_by(2) {
            bad_code[i] = 0xFF;
            bad_code[i + 1] = 0x00;
        }
        assert!(rusty_warnings(&bad_code).contains(&Warning::BadHuffmanCode));
        let e = decode(&bad_code).unwrap_err().to_string();
        assert!(e.contains("damaged JPEG"), "{e}");
        // The first two restart markers swapped.
        let mut swapped = jpeg(true);
        let (_, data) = first_scan(&swapped);
        let rst: Vec<usize> = (data..swapped.len() - 1).filter(|&i| swapped[i] == 0xFF && (0xD0..=0xD7).contains(&swapped[i + 1])).take(2).collect();
        assert_eq!(rst.len(), 2);
        swapped.swap(rst[0] + 1, rst[1] + 1);
        assert!(rusty_warnings(&swapped).contains(&Warning::RestartMarkerMismatch));
        assert!(decode(&swapped).is_err());
    }

    #[test]
    fn a_12_bit_jpeg_is_refused_as_with_rusty_jpeg_0_4_7() {
        // The 8-bit file relabelled as extended sequential (SOF1) at 12 bits: rusty_jpeg 0.4.14
        // reads that header and would hand back 16-bit samples.
        let mut twelve = jpeg(false);
        let sof = twelve.windows(2).position(|w| w == [0xFF, 0xC0]).unwrap();
        twelve[sof + 1] = 0xC1;
        twelve[sof + 4] = 12;
        let mut dec = rusty_jpeg::decode::Decoder::new(&twelve[..]);
        dec.read_info().expect("rusty_jpeg 0.4.14 reads a 12-bit header");
        assert_eq!(dec.frame_header().map(|f| f.precision), Some(12));
        assert!(probe(&twelve).is_err());
        assert!(decode(&twelve).is_err());
    }
}
