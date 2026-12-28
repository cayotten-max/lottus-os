//! High-speed off-UI-thread decoding using `zune-image` (SIMD) for static images and
//! full multi-frame canvas decoding for animated GIF and WebP media.

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use image::codecs::gif::GifDecoder;
use image::codecs::webp::WebPDecoder;
use image::{AnimationDecoder, Delay};
use zune_core::bit_depth::BitDepth;
use zune_core::colorspace::ColorSpace;
use zune_core::options::DecoderOptions;
use zune_image::image::Image as ZuneImage;

use crate::error::{ViewError, ViewResult};
use crate::media::{DecodedFrame, DecodedMedia, MediaFormat, MediaMetadata};

/// Fallback frame delay applied when a GIF specifies `0 ms` (matches standard browser/OS behavior).
pub const DEFAULT_ZERO_DELAY_FALLBACK: Duration = Duration::from_millis(100);

/// Decodes a media file asynchronously on a `tokio` blocking pool thread.
pub async fn decode_file_async(path: PathBuf) -> ViewResult<Arc<DecodedMedia>> {
    let target = path.clone();
    tokio::task::spawn_blocking(move || decode_file_sync(&target))
        .await
        .map_err(|err| ViewError::WorkerJoin(err.to_string()))?
        .map(Arc::new)
}

/// Decodes raw in-memory media bytes asynchronously on a `tokio` blocking pool thread.
pub async fn decode_bytes_async(
    bytes: Vec<u8>,
    file_name: String,
    path: Option<PathBuf>,
) -> ViewResult<Arc<DecodedMedia>> {
    tokio::task::spawn_blocking(move || decode_bytes_sync(&bytes, &file_name, path))
        .await
        .map_err(|err| ViewError::WorkerJoin(err.to_string()))?
        .map(Arc::new)
}

/// Synchronous file decoder meant to run inside `tokio::task::spawn_blocking` or unit tests.
pub fn decode_file_sync(path: &Path) -> ViewResult<DecodedMedia> {
    let bytes = std::fs::read(path).map_err(|source| ViewError::Io {
        path: path.to_path_buf(),
        source,
    })?;

    let file_name = path
        .file_name()
        .map_or_else(|| "media".to_owned(), |n| n.to_string_lossy().into_owned());

    decode_bytes_sync(&bytes, &file_name, Some(path.to_path_buf()))
}

/// Synchronous in-memory decoder choosing `zune-image` (SIMD) for static images and
/// full animation decoders for GIF / WebP.
pub fn decode_bytes_sync(
    bytes: &[u8],
    file_name: &str,
    path: Option<PathBuf>,
) -> ViewResult<DecodedMedia> {
    if bytes.is_empty() {
        return Err(ViewError::Unsupported {
            reason: "input buffer is empty".to_owned(),
        });
    }

    let started = Instant::now();
    let ext = Path::new(file_name).extension().and_then(|e| e.to_str());
    let format = MediaFormat::detect(bytes, ext);

    let (frames, color_profile, backend) = match format {
        MediaFormat::Gif => decode_gif_frames(bytes)?,
        MediaFormat::WebP => decode_webp_frames(bytes)?,
        MediaFormat::Jpeg
        | MediaFormat::Png
        | MediaFormat::Bmp
        | MediaFormat::Qoi
        | MediaFormat::Ppm => decode_static_with_zune_or_fallback(bytes, format)?,
        MediaFormat::Ico | MediaFormat::Tga | MediaFormat::Tiff | MediaFormat::Unknown => {
            decode_static_with_image_crate(bytes, format)?
        }
    };

    let first = frames.first().ok_or_else(|| ViewError::Unsupported {
        reason: "decoder produced zero frames".to_owned(),
    })?;
    let width = first.width;
    let height = first.height;
    let frame_count = frames.len();
    let is_animated = frame_count > 1;

    let total_duration = if is_animated {
        frames
            .iter()
            .fold(Duration::ZERO, |acc, frame| acc.saturating_add(frame.delay))
    } else {
        Duration::ZERO
    };

    let nominal_fps = compute_nominal_fps(frame_count, total_duration);
    let metadata = MediaMetadata {
        path,
        file_name: file_name.to_owned(),
        format,
        decoder_backend: backend.to_owned(),
        width,
        height,
        file_size_bytes: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
        color_profile,
        frame_count,
        is_animated,
        total_duration,
        nominal_fps,
        decode_time: started.elapsed(),
    };

    Ok(DecodedMedia { metadata, frames })
}

fn decode_static_with_zune_or_fallback(
    bytes: &[u8],
    format: MediaFormat,
) -> ViewResult<(Vec<DecodedFrame>, String, &'static str)> {
    if let Ok(decoded) = decode_with_zune(bytes) {
        return Ok(decoded);
    }

    decode_static_with_image_crate(bytes, format)
}

fn decode_with_zune(bytes: &[u8]) -> ViewResult<(Vec<DecodedFrame>, String, &'static str)> {
    let options = DecoderOptions::default().set_strict_mode(false);
    let mut img =
        ZuneImage::read(Cursor::new(bytes), options).map_err(|err| ViewError::Decode {
            format: "zune-image",
            message: format!("{err:?}"),
        })?;

    let (w_usize, h_usize) = img.dimensions();
    let width = u32::try_from(w_usize).map_err(|_| ViewError::Unsupported {
        reason: "image width exceeds u32".to_owned(),
    })?;
    let height = u32::try_from(h_usize).map_err(|_| ViewError::Unsupported {
        reason: "image height exceeds u32".to_owned(),
    })?;

    let color_profile = describe_zune_color(img.colorspace(), img.depth());

    if img.colorspace() != ColorSpace::RGBA {
        img.convert_color(ColorSpace::RGBA)
            .map_err(|err| ViewError::Decode {
                format: "zune-image",
                message: format!("RGBA conversion failed: {err:?}"),
            })?;
    }

    if img.depth() != BitDepth::Eight {
        img.convert_depth(BitDepth::Eight)
            .map_err(|err| ViewError::Decode {
                format: "zune-image",
                message: format!("8-bit depth conversion failed: {err:?}"),
            })?;
    }

    let mut frames_u8 = img.flatten_to_u8();
    let rgba = frames_u8
        .drain(..)
        .next()
        .ok_or_else(|| ViewError::Decode {
            format: "zune-image",
            message: "empty pixel frame".to_owned(),
        })?;

    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|px| px.checked_mul(4))
        .ok_or_else(|| ViewError::Unsupported {
            reason: "image dimensions overflow RGBA buffer size".to_owned(),
        })?;

    if rgba.len() != expected {
        return Err(ViewError::Decode {
            format: "zune-image",
            message: format!(
                "unexpected RGBA byte length {} (expected {expected})",
                rgba.len()
            ),
        });
    }

    Ok((
        vec![DecodedFrame {
            width,
            height,
            rgba: Arc::new(rgba),
            delay: Duration::ZERO,
        }],
        color_profile,
        "zune-image SIMD",
    ))
}

fn decode_static_with_image_crate(
    bytes: &[u8],
    format: MediaFormat,
) -> ViewResult<(Vec<DecodedFrame>, String, &'static str)> {
    let dynamic = image::load_from_memory(bytes).map_err(|err| ViewError::Decode {
        format: format.label(),
        message: err.to_string(),
    })?;
    let color_profile = format!("{:?}", dynamic.color());
    let rgba_img = dynamic.to_rgba8();
    let (width, height) = rgba_img.dimensions();

    Ok((
        vec![DecodedFrame {
            width,
            height,
            rgba: Arc::new(rgba_img.into_raw()),
            delay: Duration::ZERO,
        }],
        color_profile,
        "image fallback",
    ))
}

fn decode_gif_frames(bytes: &[u8]) -> ViewResult<(Vec<DecodedFrame>, String, &'static str)> {
    let decoder = GifDecoder::new(Cursor::new(bytes)).map_err(|err| ViewError::Decode {
        format: "GIF",
        message: err.to_string(),
    })?;

    let raw_frames = decoder
        .into_frames()
        .collect_frames()
        .map_err(|err| ViewError::Decode {
            format: "GIF",
            message: err.to_string(),
        })?;

    if raw_frames.is_empty() {
        return Err(ViewError::Unsupported {
            reason: "GIF contains zero frames".to_owned(),
        });
    }

    let frames = raw_frames
        .into_iter()
        .map(|frame| {
            let delay = normalize_frame_delay(frame.delay());
            let buffer = frame.into_buffer();
            let (width, height) = buffer.dimensions();
            DecodedFrame {
                width,
                height,
                rgba: Arc::new(buffer.into_raw()),
                delay,
            }
        })
        .collect();

    Ok((frames, "Indexed Palette -> RGBA8".to_owned(), "image GIF"))
}

fn decode_webp_frames(bytes: &[u8]) -> ViewResult<(Vec<DecodedFrame>, String, &'static str)> {
    let decoder = WebPDecoder::new(Cursor::new(bytes)).map_err(|err| ViewError::Decode {
        format: "WebP",
        message: err.to_string(),
    })?;

    if decoder.has_animation() {
        let raw_frames =
            decoder
                .into_frames()
                .collect_frames()
                .map_err(|err| ViewError::Decode {
                    format: "WebP",
                    message: err.to_string(),
                })?;

        if raw_frames.is_empty() {
            return Err(ViewError::Unsupported {
                reason: "animated WebP contains zero frames".to_owned(),
            });
        }

        let frames = raw_frames
            .into_iter()
            .map(|frame| {
                let delay = normalize_frame_delay(frame.delay());
                let buffer = frame.into_buffer();
                let (width, height) = buffer.dimensions();
                DecodedFrame {
                    width,
                    height,
                    rgba: Arc::new(buffer.into_raw()),
                    delay,
                }
            })
            .collect();

        return Ok((frames, "WebP Animated -> RGBA8".to_owned(), "image WebP"));
    }

    decode_static_with_image_crate(bytes, MediaFormat::WebP)
}

fn normalize_frame_delay(delay: Delay) -> Duration {
    let (numer, denom) = delay.numer_denom_ms();
    if numer == 0 || denom == 0 {
        return DEFAULT_ZERO_DELAY_FALLBACK;
    }

    let millis = (u64::from(numer) * 1_000) / u64::from(denom);
    let duration = Duration::from_micros(millis);
    if duration.is_zero() {
        DEFAULT_ZERO_DELAY_FALLBACK
    } else {
        duration
    }
}

fn describe_zune_color(space: ColorSpace, depth: BitDepth) -> String {
    let depth_bits = match depth {
        BitDepth::Eight => "8-bit",
        BitDepth::Sixteen => "16-bit",
        BitDepth::Float32 => "32-bit float",
        _ => "native",
    };

    format!("{space:?} · {depth_bits}")
}

fn compute_nominal_fps(frame_count: usize, total_duration: Duration) -> Option<f32> {
    if frame_count <= 1 || total_duration.is_zero() {
        return None;
    }

    #[allow(clippy::cast_precision_loss)]
    let count = frame_count as f64;
    let fps = count / total_duration.as_secs_f64();

    #[allow(clippy::cast_possible_truncation)]
    Some(fps as f32)
}

/// Generates a crisp, deterministic animated GIF in memory (`16` frames of an Obsidian Lotus
/// geometric animation) for instant offline testing and first-launch preview.
pub fn generate_demo_animated_gif_bytes() -> ViewResult<Vec<u8>> {
    use image::codecs::gif::{GifEncoder, Repeat};
    use image::{Frame, Rgba, RgbaImage};

    let width = 128u32;
    let height = 128u32;
    let frame_total = 16u32;
    let mut output = Vec::new();

    {
        let mut encoder = GifEncoder::new_with_speed(&mut output, 10);
        encoder
            .set_repeat(Repeat::Infinite)
            .map_err(|err| ViewError::Decode {
                format: "GIF",
                message: err.to_string(),
            })?;

        let mut frames = Vec::with_capacity(frame_total as usize);
        for idx in 0..frame_total {
            let phase = f32::from(u16::try_from(idx).unwrap_or(0))
                / f32::from(u16::try_from(frame_total).unwrap_or(16))
                * std::f32::consts::TAU;

            let mut img = RgbaImage::new(width, height);
            for y in 0..height {
                for x in 0..width {
                    let fx = (f32::from(u16::try_from(x).unwrap_or(0)) - 64.0) / 56.0;
                    let fy = (f32::from(u16::try_from(y).unwrap_or(0)) - 64.0) / 56.0;
                    let dist = fx.hypot(fy);
                    let angle = fy.atan2(fx) + phase;
                    let petal = (angle * 4.0).cos().abs();
                    let ring = (dist - (0.35 + 0.32 * petal)).abs();

                    let pixel = if ring < 0.08 {
                        Rgba([0xC7, 0x7D, 0xFF, 0xFF])
                    } else if dist < 0.35 + 0.30 * petal {
                        Rgba([0x9D, 0x4E, 0xDD, 0xFF])
                    } else if dist < 0.92 {
                        Rgba([0x18, 0x12, 0x2B, 0xFF])
                    } else {
                        Rgba([0x0F, 0x0B, 0x1A, 0xFF])
                    };
                    img.put_pixel(x, y, pixel);
                }
            }

            frames.push(Frame::from_parts(
                img,
                0,
                0,
                Delay::from_numer_denom_ms(60, 1),
            ));
        }

        encoder
            .encode_frames(frames)
            .map_err(|err| ViewError::Decode {
                format: "GIF",
                message: err.to_string(),
            })?;
    }

    Ok(output)
}

#[cfg(test)]
mod tests {
    use image::codecs::gif::GifEncoder;
    use image::{Delay, Frame, ImageFormat, Rgba, RgbaImage};

    use super::*;

    fn encode_synthetic_static(format: ImageFormat, rgba: &RgbaImage) -> Vec<u8> {
        let mut buf = Cursor::new(Vec::new());
        let dynamic = image::DynamicImage::ImageRgba8(rgba.clone());
        if format == ImageFormat::Jpeg {
            dynamic
                .to_rgb8()
                .write_to(&mut buf, format)
                .expect("synthetic JPEG encode must succeed");
        } else {
            dynamic
                .write_to(&mut buf, format)
                .expect("synthetic image encode must succeed");
        }
        buf.into_inner()
    }

    #[test]
    fn zune_image_decodes_synthetic_png_jpeg_and_bmp_with_exact_dimensions() {
        let img = RgbaImage::from_pixel(16, 12, Rgba([0x9D, 0x4E, 0xDD, 0xFF]));

        let png_bytes = encode_synthetic_static(ImageFormat::Png, &img);
        let decoded_png =
            decode_bytes_sync(&png_bytes, "lotus.png", None).expect("PNG decode must succeed");
        assert_eq!(decoded_png.metadata.format, MediaFormat::Png);
        assert_eq!(decoded_png.metadata.decoder_backend, "zune-image SIMD");
        assert_eq!(decoded_png.metadata.width, 16);
        assert_eq!(decoded_png.metadata.height, 12);
        assert!(!decoded_png.is_animated());
        assert_eq!(&decoded_png.frames[0].rgba[..4], &[0x9D, 0x4E, 0xDD, 0xFF]);

        let jpg_bytes = encode_synthetic_static(ImageFormat::Jpeg, &img);
        let decoded_jpg =
            decode_bytes_sync(&jpg_bytes, "lotus.jpg", None).expect("JPEG decode must succeed");
        assert_eq!(decoded_jpg.metadata.format, MediaFormat::Jpeg);
        assert_eq!(decoded_jpg.metadata.decoder_backend, "zune-image SIMD");
        assert_eq!(decoded_jpg.metadata.width, 16);
        assert_eq!(decoded_jpg.metadata.height, 12);

        let bmp_bytes = encode_synthetic_static(ImageFormat::Bmp, &img);
        let decoded_bmp =
            decode_bytes_sync(&bmp_bytes, "lotus.bmp", None).expect("BMP decode must succeed");
        assert_eq!(decoded_bmp.metadata.format, MediaFormat::Bmp);
        assert_eq!(decoded_bmp.metadata.width, 16);
        assert_eq!(decoded_bmp.metadata.height, 12);
    }

    #[test]
    fn animated_gif_preserves_frame_count_delays_and_nominal_fps() {
        let mut gif_bytes = Vec::new();
        {
            let mut encoder = GifEncoder::new(&mut gif_bytes);
            let f1 = Frame::from_parts(
                RgbaImage::from_pixel(8, 8, Rgba([0x0F, 0x0B, 0x1A, 0xFF])),
                0,
                0,
                Delay::from_numer_denom_ms(40, 1),
            );
            let f2 = Frame::from_parts(
                RgbaImage::from_pixel(8, 8, Rgba([0x9D, 0x4E, 0xDD, 0xFF])),
                0,
                0,
                Delay::from_numer_denom_ms(80, 1),
            );
            let f3 = Frame::from_parts(
                RgbaImage::from_pixel(8, 8, Rgba([0xC7, 0x7D, 0xFF, 0xFF])),
                0,
                0,
                Delay::from_numer_denom_ms(120, 1),
            );
            encoder
                .encode_frames([f1, f2, f3])
                .expect("synthetic GIF encode must succeed");
        }

        let decoded =
            decode_bytes_sync(&gif_bytes, "anim.gif", None).expect("GIF decode must succeed");
        assert_eq!(decoded.metadata.format, MediaFormat::Gif);
        assert!(decoded.is_animated());
        assert_eq!(decoded.metadata.frame_count, 3);
        assert_eq!(decoded.frames[0].delay, Duration::from_millis(40));
        assert_eq!(decoded.frames[1].delay, Duration::from_millis(80));
        assert_eq!(decoded.frames[2].delay, Duration::from_millis(120));
        assert_eq!(decoded.metadata.total_duration, Duration::from_millis(240));
        let fps = decoded
            .metadata
            .nominal_fps
            .expect("animated GIF must report nominal FPS");
        assert!((fps - 12.5).abs() < 0.2);
    }

    #[test]
    fn demo_gif_generator_produces_valid_16_frame_animation() {
        let bytes = generate_demo_animated_gif_bytes().expect("demo GIF generation must succeed");
        let decoded = decode_bytes_sync(&bytes, "obsidian-lotus-demo.gif", None)
            .expect("demo GIF decode must succeed");
        assert_eq!(decoded.metadata.frame_count, 16);
        assert_eq!(decoded.metadata.width, 128);
        assert_eq!(decoded.metadata.height, 128);
        assert!(decoded.is_animated());
    }
}
