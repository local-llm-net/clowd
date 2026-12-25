//! Built-in OCR using the ocrs engine.
//!
//! This module provides OCR capabilities without requiring external system dependencies.
//! Models are automatically downloaded to ~/.cache/ocrs on first use.

use crate::{ClowdError, Result};
use image::{DynamicImage, ImageReader};
use ocrs::{ImageSource, OcrEngine, OcrEngineParams};
use rten::Model;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::OnceLock;
use tracing::{debug, info, warn};

/// Global OCR engine (lazy initialized).
static OCR_ENGINE: OnceLock<Option<OcrEngine>> = OnceLock::new();

/// Get the OCR models cache directory.
fn models_cache_dir() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("ocrs")
}

/// Model URLs from the ocrs-models repository.
const DETECTION_MODEL_URL: &str =
    "https://ocrs-models.s3-accelerate.amazonaws.com/text-detection.rten";
const RECOGNITION_MODEL_URL: &str =
    "https://ocrs-models.s3-accelerate.amazonaws.com/text-recognition.rten";

/// Download a model file if not already cached.
fn download_model(url: &str, filename: &str) -> Result<PathBuf> {
    let cache_dir = models_cache_dir();
    std::fs::create_dir_all(&cache_dir)
        .map_err(|e| ClowdError::conversion(format!("Failed to create cache dir: {}", e)))?;

    let model_path = cache_dir.join(filename);

    if model_path.exists() {
        debug!("Using cached model: {}", model_path.display());
        return Ok(model_path);
    }

    info!("Downloading OCR model: {} -> {}", url, model_path.display());

    // Use a simple blocking HTTP request
    let response = ureq::get(url)
        .call()
        .map_err(|e| ClowdError::conversion(format!("Failed to download model: {}", e)))?;

    let mut reader = response.into_reader();
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut reader, &mut bytes)
        .map_err(|e| ClowdError::conversion(format!("Failed to read model data: {}", e)))?;

    std::fs::write(&model_path, &bytes)
        .map_err(|e| ClowdError::conversion(format!("Failed to save model: {}", e)))?;

    info!("Downloaded OCR model: {}", model_path.display());
    Ok(model_path)
}

/// Initialize the OCR engine (downloads models if needed).
fn init_ocr_engine() -> Result<OcrEngine> {
    // Download models if needed
    let detection_path = download_model(DETECTION_MODEL_URL, "text-detection.rten")?;
    let recognition_path = download_model(RECOGNITION_MODEL_URL, "text-recognition.rten")?;

    // Load models
    let detection_model = Model::load_file(&detection_path)
        .map_err(|e| ClowdError::conversion(format!("Failed to load detection model: {}", e)))?;
    let recognition_model = Model::load_file(&recognition_path)
        .map_err(|e| ClowdError::conversion(format!("Failed to load recognition model: {}", e)))?;

    // Create engine
    let engine = OcrEngine::new(OcrEngineParams {
        detection_model: Some(detection_model),
        recognition_model: Some(recognition_model),
        ..Default::default()
    })
    .map_err(|e| ClowdError::conversion(format!("Failed to create OCR engine: {}", e)))?;

    Ok(engine)
}

/// Get or initialize the global OCR engine.
fn get_ocr_engine() -> Result<&'static OcrEngine> {
    let engine = OCR_ENGINE.get_or_init(|| match init_ocr_engine() {
        Ok(e) => {
            info!("OCR engine initialized successfully");
            Some(e)
        }
        Err(e) => {
            warn!("Failed to initialize OCR engine: {}", e);
            None
        }
    });

    engine
        .as_ref()
        .ok_or_else(|| ClowdError::conversion("OCR engine not available"))
}

/// Check if the built-in OCR engine is available.
pub fn is_ocr_available() -> bool {
    get_ocr_engine().is_ok()
}

/// Perform OCR on image bytes.
///
/// # Example
/// ```rust,no_run
/// use clowd_core::ocr::ocr_image;
///
/// let image_bytes = std::fs::read("document.png").unwrap();
/// let text = ocr_image(&image_bytes).unwrap();
/// println!("Recognized text: {}", text);
/// ```
pub fn ocr_image(image_bytes: &[u8]) -> Result<String> {
    let engine = get_ocr_engine()?;

    // Decode image
    let img = ImageReader::new(Cursor::new(image_bytes))
        .with_guessed_format()
        .map_err(|e| ClowdError::conversion(format!("Failed to read image format: {}", e)))?
        .decode()
        .map_err(|e| ClowdError::conversion(format!("Failed to decode image: {}", e)))?;

    ocr_dynamic_image(engine, &img)
}

/// Decode an explicitly attached picture into bounded RGB pixels for mtmd.
#[cfg(windows)]
pub fn vision_pixels(path: &std::path::Path) -> Result<(u32, u32, Vec<u8>)> {
    use std::io::Read;
    const MAX: u64 = 12 * 1024 * 1024;
    let file =
        std::fs::File::open(path).map_err(|_| ClowdError::conversion("Cannot open the image"))?;
    if !file.metadata().is_ok_and(|m| m.is_file() && m.len() <= MAX) {
        return Err(ClowdError::conversion("Choose an image up to 12 MiB"));
    }
    let mut data = Vec::new();
    file.take(MAX + 1)
        .read_to_end(&mut data)
        .map_err(|_| ClowdError::conversion("Could not read the image"))?;
    vision_pixels_from_bytes(&data)
}

#[cfg(windows)]
pub fn vision_pixels_from_bytes(data: &[u8]) -> Result<(u32, u32, Vec<u8>)> {
    const MAX: u64 = 12 * 1024 * 1024;
    let mut reader = ImageReader::new(Cursor::new(data))
        .with_guessed_format()
        .map_err(|_| ClowdError::conversion("Invalid image"))?;
    if data.len() as u64 > MAX
        || !matches!(
            reader.format(),
            Some(image::ImageFormat::Jpeg | image::ImageFormat::Png | image::ImageFormat::WebP)
        )
    {
        return Err(ClowdError::conversion(
            "Choose a PNG, JPEG or WebP image up to 12 MiB",
        ));
    }
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let img = reader
        .decode()
        .map_err(|_| ClowdError::conversion("Could not decode image. Try a smaller picture."))?;
    let pixels = if img.width().max(img.height()) > 1024 {
        img.thumbnail(1024, 1024)
    } else {
        img
    }
    .into_rgb8();
    Ok((pixels.width(), pixels.height(), pixels.into_raw()))
}

/// Perform OCR on a DynamicImage.
fn ocr_dynamic_image(engine: &OcrEngine, img: &DynamicImage) -> Result<String> {
    // Convert to RGB8
    let rgb_img = img.to_rgb8();
    let (width, height) = rgb_img.dimensions();

    // Create image source
    let img_source = ImageSource::from_bytes(rgb_img.as_raw(), (width, height))
        .map_err(|e| ClowdError::conversion(format!("Failed to create image source: {}", e)))?;

    // Prepare input
    let ocr_input = engine
        .prepare_input(img_source)
        .map_err(|e| ClowdError::conversion(format!("Failed to prepare OCR input: {}", e)))?;

    // Detect and recognize text
    let word_rects = engine
        .detect_words(&ocr_input)
        .map_err(|e| ClowdError::conversion(format!("Word detection failed: {}", e)))?;

    let line_rects = engine.find_text_lines(&ocr_input, &word_rects);

    let line_texts = engine
        .recognize_text(&ocr_input, &line_rects)
        .map_err(|e| ClowdError::conversion(format!("Text recognition failed: {}", e)))?;

    // Collect text lines (TextLine implements Display)
    let text: String = line_texts
        .iter()
        .filter_map(|line| line.as_ref())
        .map(|line| line.to_string())
        .filter(|s| !s.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n");

    Ok(text)
}

/// Perform OCR on a PDF file (renders pages to images first).
///
/// This requires pdftoppm (poppler-utils) for PDF to image conversion.
pub fn ocr_pdf(pdf_bytes: &[u8]) -> Result<String> {
    use std::io::Write;
    use std::process::Command;

    // Check if pdftoppm is available
    let pdftoppm_available = Command::new("pdftoppm")
        .arg("-v")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);

    if !pdftoppm_available {
        return Err(ClowdError::conversion(
            "pdftoppm (poppler-utils) is required for PDF OCR. Install with: apt install poppler-utils",
        ));
    }

    let engine = get_ocr_engine()?;

    let temp_dir = std::env::temp_dir();
    let pdf_path = temp_dir.join(format!("clowd_ocr_pdf_{}.pdf", std::process::id()));
    let img_prefix = temp_dir.join(format!("clowd_ocr_page_{}", std::process::id()));

    // Write PDF to temp file
    let mut file = std::fs::File::create(&pdf_path)
        .map_err(|e| ClowdError::conversion(format!("Failed to create temp PDF: {}", e)))?;
    file.write_all(pdf_bytes)
        .map_err(|e| ClowdError::conversion(format!("Failed to write temp PDF: {}", e)))?;
    drop(file);

    // Convert PDF pages to images
    let output = Command::new("pdftoppm")
        .arg("-png")
        .arg("-r")
        .arg("300") // 300 DPI for good OCR quality
        .arg(&pdf_path)
        .arg(&img_prefix)
        .output();

    // Clean up PDF
    let _ = std::fs::remove_file(&pdf_path);

    output.map_err(|e| ClowdError::conversion(format!("Failed to run pdftoppm: {}", e)))?;

    // Find and OCR all page images
    let mut all_text = String::new();

    if let Ok(entries) = std::fs::read_dir(&temp_dir) {
        let mut page_files: Vec<_> = entries
            .filter_map(|e| e.ok())
            .filter(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                name.starts_with(&format!("clowd_ocr_page_{}", std::process::id()))
                    && name.ends_with(".png")
            })
            .collect();

        // Sort to maintain page order
        page_files.sort_by_key(|a| a.file_name());

        for (page_num, entry) in page_files.iter().enumerate() {
            let img_path = entry.path();
            debug!("OCR processing page {}", page_num + 1);

            if let Ok(img_bytes) = std::fs::read(&img_path) {
                // Decode and OCR the image
                let img_result = ImageReader::new(Cursor::new(&img_bytes))
                    .with_guessed_format()
                    .ok()
                    .and_then(|r| r.decode().ok());

                if let Some(img) = img_result {
                    match ocr_dynamic_image(engine, &img) {
                        Ok(page_text) => {
                            if !all_text.is_empty() {
                                all_text.push_str("\n\n");
                            }
                            all_text.push_str(&page_text);
                        }
                        Err(e) => {
                            warn!("OCR failed for page {}: {}", page_num + 1, e);
                        }
                    }
                }
            }

            // Clean up page image
            let _ = std::fs::remove_file(&img_path);
        }
    }

    Ok(all_text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_models_cache_dir() {
        let dir = models_cache_dir();
        assert!(dir.to_string_lossy().contains("ocrs"));
    }

    #[test]
    fn test_is_ocr_available() {
        // This will attempt to initialize the engine
        // May fail in CI without network, but shouldn't panic
        let _ = is_ocr_available();
    }
}
