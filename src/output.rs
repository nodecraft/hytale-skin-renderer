//! Image export functionality (PNG and GIF)

use crate::error::{Error, Result};
use image::{codecs::gif::GifEncoder, Frame, ImageFormat, RgbaImage};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

/// Export an RGBA image to a PNG file
pub fn export_png(image: &RgbaImage, path: &Path) -> Result<()> {
    image
        .save_with_format(path, ImageFormat::Png)
        .map_err(|e| Error::Image(e))
}

/// Export an RGBA image to PNG bytes
pub fn export_png_bytes(image: &RgbaImage) -> Result<Vec<u8>> {
    let mut buffer = Vec::new();
    let mut cursor = std::io::Cursor::new(&mut buffer);
    image
        .write_to(&mut cursor, ImageFormat::Png)
        .map_err(|e| Error::Image(e))?;
    Ok(buffer)
}

/// Create an RGBA image buffer of the specified size
pub fn create_image_buffer(width: u32, height: u32) -> RgbaImage {
    RgbaImage::new(width, height)
}

/// Export a sequence of RGBA images as an animated GIF
///
/// # Arguments
/// * `frames` - Slice of RGBA images to include in the animation
/// * `path` - Output path for the GIF file
/// * `frame_delay_ms` - Delay between frames in milliseconds (e.g., 33 for ~30fps, 16 for ~60fps)
///
/// # Returns
/// Result indicating success or failure
pub fn export_gif(frames: &[RgbaImage], path: &Path, frame_delay_ms: u16) -> Result<()> {
    export_gif_owned(frames.to_vec(), path, frame_delay_ms)
}

/// Export a sequence of RGBA images as an animated GIF using ffmpeg.
///
/// This requires `ffmpeg` to be available on PATH.
pub fn export_gif_auto(
    frames: Vec<RgbaImage>,
    path: &Path,
    frame_delay_ms: u16,
    encode_workers: u32,
) -> Result<()> {
    if !is_ffmpeg_available() {
        return Err(Error::Parse(
            "ffmpeg not found on PATH (required for GIF encoding)".to_string(),
        ));
    }

    let fps = (1000 / frame_delay_ms as u32).max(1);
    export_gif_ffmpeg(frames, path, fps, encode_workers)
}

/// Export a sequence of RGBA images as an animated GIF without cloning frames
///
/// This variant consumes the frame buffer so encoding can avoid per-frame clones.
pub fn export_gif_owned(frames: Vec<RgbaImage>, path: &Path, frame_delay_ms: u16) -> Result<()> {
    if frames.is_empty() {
        return Err(Error::Parse("No frames provided for GIF".to_string()));
    }

    let file = File::create(path).map_err(|e| Error::Io(e))?;
    let mut encoder = GifEncoder::new(file);

    // Set repeat to infinite loop
    encoder
        .set_repeat(image::codecs::gif::Repeat::Infinite)
        .map_err(|e| Error::Image(e))?;

    // Convert frame delay from ms to centiseconds (GIF uses 10ms units)
    let delay_centisecs = (frame_delay_ms / 10).max(1) as u32;

    for frame_image in frames {
        // Create a frame with the specified delay
        let frame = Frame::from_parts(
            frame_image,
            0,
            0,
            image::Delay::from_numer_denom_ms(delay_centisecs * 10, 1),
        );
        encoder.encode_frame(frame).map_err(|e| Error::Image(e))?;
    }

    Ok(())
}

/// Export a sequence of RGBA images as a WebM animation.
///
/// This requires `ffmpeg` to be available on PATH.
pub fn export_webm(frames: Vec<RgbaImage>, path: &Path, fps: u32) -> Result<()> {
    export_webm_with_threads(frames, path, fps, 0)
}

/// Export a sequence of RGBA images as a WebM animation with encoder threading.
///
/// This requires `ffmpeg` to be available on PATH.
pub fn export_webm_with_threads(
    frames: Vec<RgbaImage>,
    path: &Path,
    fps: u32,
    encode_workers: u32,
) -> Result<()> {
    if !is_ffmpeg_available() {
        return Err(Error::Parse(
            "ffmpeg not found on PATH (required for WebM encoding)".to_string(),
        ));
    }
    if frames.is_empty() {
        return Err(Error::Parse("No frames provided for WebM".to_string()));
    }

    let output_path = resolve_output_path(path)?;

    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| Error::Parse(format!("Failed to generate timestamp: {}", e)))?
        .as_nanos();
    let temp_dir = std::env::temp_dir().join(format!("hytale_webm_{}", timestamp));
    std::fs::create_dir_all(&temp_dir).map_err(Error::Io)?;

    let cleanup = || std::fs::remove_dir_all(&temp_dir).map_err(Error::Io);

    for (index, frame) in frames.into_iter().enumerate() {
        let frame_path = temp_dir.join(format!("frame_{:04}.png", index));
        frame
            .save_with_format(&frame_path, ImageFormat::Png)
            .map_err(Error::Image)?;
    }

    let fps = fps.max(1);
    let mut command = Command::new("ffmpeg");
    command
        .arg("-y")
        .arg("-framerate")
        .arg(fps.to_string())
        .arg("-i")
        .arg("frame_%04d.png")
        .arg("-row-mt")
        .arg("1")
        .arg("-c:v")
        .arg("libvpx-vp9")
        .arg("-pix_fmt")
        .arg("yuva420p")
        .arg("-b:v")
        .arg("0")
        .arg("-crf")
        .arg("32")
        .arg("-an")
        .arg(&output_path)
        .current_dir(&temp_dir);

    if encode_workers > 0 {
        command.arg("-threads").arg(encode_workers.to_string());
    }

    let output = command.output().map_err(|e| Error::Io(e))?;

    let cleanup_result = cleanup();

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stderr = stderr.trim();
        let message = if stderr.is_empty() {
            "ffmpeg failed to encode WebM".to_string()
        } else {
            format!("ffmpeg failed to encode WebM: {}", stderr)
        };
        return Err(Error::Parse(message));
    }

    cleanup_result?;
    Ok(())
}

fn export_gif_ffmpeg(
    frames: Vec<RgbaImage>,
    path: &Path,
    fps: u32,
    encode_workers: u32,
) -> Result<()> {
    if frames.is_empty() {
        return Err(Error::Parse("No frames provided for GIF".to_string()));
    }

    let output_path = resolve_output_path(path)?;
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| Error::Parse(format!("Failed to generate timestamp: {}", e)))?
        .as_nanos();
    let temp_dir = std::env::temp_dir().join(format!("hytale_gif_{}", timestamp));
    std::fs::create_dir_all(&temp_dir).map_err(Error::Io)?;

    let cleanup = || std::fs::remove_dir_all(&temp_dir).map_err(Error::Io);

    for (index, frame) in frames.into_iter().enumerate() {
        let frame_path = temp_dir.join(format!("frame_{:04}.png", index));
        frame
            .save_with_format(&frame_path, ImageFormat::Png)
            .map_err(Error::Image)?;
    }

    let fps = fps.max(1);
    let mut palette_command = Command::new("ffmpeg");
    palette_command
        .arg("-y")
        .arg("-framerate")
        .arg(fps.to_string())
        .arg("-i")
        .arg("frame_%04d.png")
        .arg("-vf")
        .arg("palettegen=stats_mode=diff")
        .arg("palette.png")
        .current_dir(&temp_dir);

    if encode_workers > 0 {
        palette_command
            .arg("-threads")
            .arg(encode_workers.to_string());
    }

    let palette_output = palette_command.output().map_err(Error::Io)?;
    if !palette_output.status.success() {
        let stderr = String::from_utf8_lossy(&palette_output.stderr);
        let stderr = stderr.trim();
        let message = if stderr.is_empty() {
            "ffmpeg failed to generate GIF palette".to_string()
        } else {
            format!("ffmpeg failed to generate GIF palette: {}", stderr)
        };
        let _ = cleanup();
        return Err(Error::Parse(message));
    }

    let mut gif_command = Command::new("ffmpeg");
    gif_command
        .arg("-y")
        .arg("-framerate")
        .arg(fps.to_string())
        .arg("-i")
        .arg("frame_%04d.png")
        .arg("-i")
        .arg("palette.png")
        .arg("-lavfi")
        .arg("paletteuse=dither=bayer:bayer_scale=5")
        .arg("-gifflags")
        .arg("-offsetting")
        .arg("-loop")
        .arg("0")
        .arg(&output_path)
        .current_dir(&temp_dir);

    if encode_workers > 0 {
        gif_command.arg("-threads").arg(encode_workers.to_string());
    }

    let gif_output = gif_command.output().map_err(Error::Io)?;
    let cleanup_result = cleanup();

    if !gif_output.status.success() {
        let stderr = String::from_utf8_lossy(&gif_output.stderr);
        let stderr = stderr.trim();
        let message = if stderr.is_empty() {
            "ffmpeg failed to encode GIF".to_string()
        } else {
            format!("ffmpeg failed to encode GIF: {}", stderr)
        };
        return Err(Error::Parse(message));
    }

    cleanup_result?;
    Ok(())
}

fn is_ffmpeg_available() -> bool {
    Command::new("ffmpeg")
        .arg("-version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

fn resolve_output_path(path: &Path) -> Result<PathBuf> {
    if path.is_absolute() {
        Ok(path.to_path_buf())
    } else {
        std::env::current_dir()
            .map_err(Error::Io)
            .map(|dir| dir.join(path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;
    use std::fs;

    #[test]
    fn test_create_rgba_buffer() {
        let image = create_image_buffer(100, 200);
        assert_eq!(image.width(), 100);
        assert_eq!(image.height(), 200);
    }

    #[test]
    fn test_write_valid_png_file() {
        let mut image = create_image_buffer(64, 64);
        // Fill with test pattern
        for y in 0..64 {
            for x in 0..64 {
                let pixel = Rgba([(x * 4) as u8, (y * 4) as u8, 128, 255]);
                image.put_pixel(x, y, pixel);
            }
        }

        let test_path = Path::new("test_output.png");
        let result = export_png(&image, test_path);
        assert!(result.is_ok());

        // Clean up
        let _ = fs::remove_file(test_path);
    }

    #[test]
    fn test_png_file_is_readable() {
        let mut image = create_image_buffer(32, 32);
        // Fill with a simple pattern
        for y in 0..32 {
            for x in 0..32 {
                let pixel = if (x + y) % 2 == 0 {
                    Rgba([255, 255, 255, 255])
                } else {
                    Rgba([0, 0, 0, 255])
                };
                image.put_pixel(x, y, pixel);
            }
        }

        let test_path = Path::new("test_readable.png");
        export_png(&image, test_path).unwrap();

        // Try to read it back
        let loaded = image::open(test_path);
        assert!(loaded.is_ok());
        let loaded_image = loaded.unwrap();
        assert_eq!(loaded_image.width(), 32);
        assert_eq!(loaded_image.height(), 32);

        // Clean up
        let _ = fs::remove_file(test_path);
    }

    #[test]
    fn test_output_dimensions_match() {
        let width = 256;
        let height = 128;
        let image = create_image_buffer(width, height);

        let test_path = Path::new("test_dimensions.png");
        export_png(&image, test_path).unwrap();

        let loaded = image::open(test_path).unwrap();
        assert_eq!(loaded.width(), width);
        assert_eq!(loaded.height(), height);

        // Clean up
        let _ = fs::remove_file(test_path);
    }

    #[test]
    fn test_export_png_bytes() {
        let image = create_image_buffer(16, 16);
        let result = export_png_bytes(&image);

        assert!(result.is_ok());
        let bytes = result.unwrap();
        assert!(!bytes.is_empty());

        // Should be valid PNG (starts with PNG signature)
        assert!(bytes.len() > 8);
        assert_eq!(
            &bytes[0..8],
            &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]
        );
    }
}
