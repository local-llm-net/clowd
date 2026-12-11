//! Document conversion utilities.
//!
//! Converts various document formats to plain text for indexing and retrieval.
//!
//! Supported formats:
//! - Plain text (.txt)
//! - Markdown (.md, .markdown)
//! - HTML (.html, .htm)
//! - PDF (.pdf) - with OCR fallback for image-based PDFs
//! - Word documents (.docx)
//! - Rich text (.rtf) - basic support
//! - Images (.png, .jpg, .jpeg, .tiff, .bmp, .webp) - via OCR

use crate::{ClowdError, Result};
use std::io::{Cursor, Read};
use std::path::Path;
use std::process::Command;
use tracing::{debug, info, warn};

/// Supported document formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentFormat {
    /// Plain text file.
    PlainText,
    /// Markdown document.
    Markdown,
    /// HTML document.
    Html,
    /// PDF document.
    Pdf,
    /// Microsoft Word document (.docx).
    Docx,
    /// Rich Text Format.
    Rtf,
    /// Image file (for OCR).
    Image,
    /// Unknown or unsupported format.
    Unknown,
}

impl DocumentFormat {
    /// Detect format from file extension.
    pub fn from_extension(ext: &str) -> Self {
        match ext.to_lowercase().as_str() {
            "txt" | "text" => Self::PlainText,
            "md" | "markdown" => Self::Markdown,
            "html" | "htm" | "xhtml" => Self::Html,
            "pdf" => Self::Pdf,
            "docx" => Self::Docx,
            "rtf" => Self::Rtf,
            "png" | "jpg" | "jpeg" | "tiff" | "tif" | "bmp" | "webp" | "gif" => Self::Image,
            _ => Self::Unknown,
        }
    }

    /// Detect format from file path.
    pub fn from_path(path: impl AsRef<Path>) -> Self {
        path.as_ref()
            .extension()
            .and_then(|e| e.to_str())
            .map(Self::from_extension)
            .unwrap_or(Self::Unknown)
    }

    /// Detect format from MIME type.
    pub fn from_mime(mime: &str) -> Self {
        match mime.to_lowercase().as_str() {
            "text/plain" => Self::PlainText,
            "text/markdown" | "text/x-markdown" => Self::Markdown,
            "text/html" | "application/xhtml+xml" => Self::Html,
            "application/pdf" => Self::Pdf,
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document" => Self::Docx,
            "application/rtf" | "text/rtf" => Self::Rtf,
            "image/png" | "image/jpeg" | "image/tiff" | "image/bmp" | "image/webp"
            | "image/gif" => Self::Image,
            _ => Self::Unknown,
        }
    }

    /// Get common file extensions for this format.
    pub fn extensions(&self) -> &[&str] {
        match self {
            Self::PlainText => &["txt", "text"],
            Self::Markdown => &["md", "markdown"],
            Self::Html => &["html", "htm", "xhtml"],
            Self::Pdf => &["pdf"],
            Self::Docx => &["docx"],
            Self::Rtf => &["rtf"],
            Self::Image => &["png", "jpg", "jpeg", "tiff", "tif", "bmp", "webp", "gif"],
            Self::Unknown => &[],
        }
    }

    /// Check if this format is supported for conversion.
    pub fn is_supported(&self) -> bool {
        !matches!(self, Self::Unknown)
    }

    /// Check if this format requires OCR for text extraction.
    pub fn requires_ocr(&self) -> bool {
        matches!(self, Self::Image)
    }
}

/// Result of a document conversion.
#[derive(Debug, Clone)]
pub struct ConversionResult {
    /// Extracted plain text content.
    pub text: String,
    /// Detected or specified format.
    pub format: DocumentFormat,
    /// Optional title extracted from document.
    pub title: Option<String>,
    /// Optional metadata extracted from document.
    pub metadata: Option<DocumentMetadata>,
    /// Any warnings during conversion.
    pub warnings: Vec<String>,
}

/// Metadata extracted from a document.
#[derive(Debug, Clone, Default)]
pub struct DocumentMetadata {
    /// Document author.
    pub author: Option<String>,
    /// Document creation date.
    pub created: Option<String>,
    /// Document modification date.
    pub modified: Option<String>,
    /// Number of pages (for PDF).
    pub page_count: Option<u32>,
    /// Word count estimate.
    pub word_count: Option<u32>,
}

/// Convert a file to plain text.
///
/// Automatically detects the format from the file extension.
///
/// # Example
/// ```rust,no_run
/// use clowd_core::conversion::convert_file;
///
/// let result = convert_file("/path/to/document.pdf").unwrap();
/// println!("Extracted {} characters", result.text.len());
/// ```
pub fn convert_file(path: impl AsRef<Path>) -> Result<ConversionResult> {
    let path = path.as_ref();
    let format = DocumentFormat::from_path(path);

    if !format.is_supported() {
        return Err(ClowdError::conversion(format!(
            "Unsupported file format: {}",
            path.extension()
                .and_then(|e| e.to_str())
                .unwrap_or("unknown")
        )));
    }

    let bytes = std::fs::read(path)
        .map_err(|e| ClowdError::conversion(format!("Failed to read file: {}", e)))?;

    convert_bytes(&bytes, format)
}

/// Convert bytes to plain text with explicit format.
pub fn convert_bytes(bytes: &[u8], format: DocumentFormat) -> Result<ConversionResult> {
    convert_bytes_with_options(bytes, format, &ConversionOptions::default())
}

/// Options for document conversion.
#[derive(Debug, Clone)]
pub struct ConversionOptions {
    /// Enable OCR for image-based documents.
    pub enable_ocr: bool,
    /// OCR language (e.g., "eng", "deu", "fra"). Default is "eng".
    pub ocr_language: String,
    /// Try OCR as fallback when PDF text extraction yields no results.
    pub ocr_fallback_for_pdf: bool,
}

impl Default for ConversionOptions {
    fn default() -> Self {
        Self {
            enable_ocr: true,
            ocr_language: "eng".to_string(),
            ocr_fallback_for_pdf: true,
        }
    }
}

impl ConversionOptions {
    /// Create options with OCR disabled.
    pub fn without_ocr() -> Self {
        Self {
            enable_ocr: false,
            ..Default::default()
        }
    }

    /// Set the OCR language.
    pub fn with_language(mut self, lang: impl Into<String>) -> Self {
        self.ocr_language = lang.into();
        self
    }
}

/// Convert bytes to plain text with explicit format and options.
pub fn convert_bytes_with_options(
    bytes: &[u8],
    format: DocumentFormat,
    options: &ConversionOptions,
) -> Result<ConversionResult> {
    debug!("Converting document of format {:?}", format);

    match format {
        DocumentFormat::PlainText => convert_plain_text(bytes),
        DocumentFormat::Markdown => convert_markdown(bytes),
        DocumentFormat::Html => convert_html(bytes),
        DocumentFormat::Pdf => convert_pdf_with_options(bytes, options),
        DocumentFormat::Docx => convert_docx(bytes),
        DocumentFormat::Rtf => convert_rtf(bytes),
        DocumentFormat::Image => convert_image(bytes, options),
        DocumentFormat::Unknown => Err(ClowdError::conversion("Unknown document format")),
    }
}

/// Convert plain text bytes to string.
fn convert_plain_text(bytes: &[u8]) -> Result<ConversionResult> {
    let text = decode_text(bytes)?;
    Ok(ConversionResult {
        text,
        format: DocumentFormat::PlainText,
        title: None,
        metadata: None,
        warnings: vec![],
    })
}

/// Convert markdown (keep as-is since it's already text).
fn convert_markdown(bytes: &[u8]) -> Result<ConversionResult> {
    let text = decode_text(bytes)?;

    // Try to extract title from first heading
    let title = extract_markdown_title(&text);

    Ok(ConversionResult {
        text,
        format: DocumentFormat::Markdown,
        title,
        metadata: None,
        warnings: vec![],
    })
}

/// Extract title from markdown (first # heading).
fn extract_markdown_title(text: &str) -> Option<String> {
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(title) = trimmed.strip_prefix("# ") {
            return Some(title.trim().to_string());
        }
    }
    None
}

/// Convert HTML to plain text.
fn convert_html(bytes: &[u8]) -> Result<ConversionResult> {
    let html = decode_text(bytes)?;
    let mut warnings = vec![];

    // Extract title from <title> tag
    let title = extract_html_title(&html);

    // Convert HTML to plain text
    let text = html2text::from_read(html.as_bytes(), 80);

    // Clean up excessive whitespace
    let text = clean_whitespace(&text);

    if text.is_empty() {
        warnings.push("No text content extracted from HTML".to_string());
    }

    Ok(ConversionResult {
        text,
        format: DocumentFormat::Html,
        title,
        metadata: None,
        warnings,
    })
}

/// Extract title from HTML <title> tag.
fn extract_html_title(html: &str) -> Option<String> {
    let html_lower = html.to_lowercase();
    if let Some(start) = html_lower.find("<title>") {
        if let Some(end) = html_lower[start..].find("</title>") {
            let title_start = start + 7; // len("<title>")
            let title_end = start + end;
            if title_end > title_start {
                return Some(html[title_start..title_end].trim().to_string());
            }
        }
    }
    None
}

/// Convert PDF to plain text with options.
fn convert_pdf_with_options(bytes: &[u8], options: &ConversionOptions) -> Result<ConversionResult> {
    let mut warnings = vec![];

    let text = pdf_extract::extract_text_from_mem(bytes)
        .map_err(|e| ClowdError::conversion(format!("PDF extraction failed: {}", e)))?;

    // Clean up the text
    let mut text = clean_whitespace(&text);

    // If no text extracted and OCR is enabled, try OCR
    if text.is_empty() || count_words(&text) < 10 {
        if options.enable_ocr && options.ocr_fallback_for_pdf {
            debug!("PDF appears to be image-based, attempting OCR");
            // Try built-in OCR first, then fall back to Tesseract
            let ocr_result = crate::ocr::ocr_pdf(bytes).or_else(|e| {
                if is_tesseract_available() {
                    warn!("Built-in PDF OCR failed, trying Tesseract: {}", e);
                    ocr_pdf_bytes_tesseract(bytes, &options.ocr_language)
                } else {
                    Err(e)
                }
            });

            match ocr_result {
                Ok(ocr_text) => {
                    if !ocr_text.is_empty() {
                        info!("OCR extracted {} characters from PDF", ocr_text.len());
                        text = ocr_text;
                        warnings.push("Text extracted via OCR (image-based PDF)".to_string());
                    } else {
                        warnings.push("OCR found no text in PDF".to_string());
                    }
                }
                Err(e) => {
                    warn!("OCR fallback failed: {}", e);
                    warnings.push(format!("OCR fallback failed: {}", e));
                }
            }
        } else {
            warnings.push("No text content extracted from PDF (may be image-based)".to_string());
        }
    }

    // Try to get page count
    let page_count = estimate_pdf_pages(&text);

    let metadata = DocumentMetadata {
        page_count,
        word_count: Some(count_words(&text)),
        ..Default::default()
    };

    Ok(ConversionResult {
        text,
        format: DocumentFormat::Pdf,
        title: None, // PDF metadata extraction is complex
        metadata: Some(metadata),
        warnings,
    })
}

/// Estimate PDF page count from form feed characters.
fn estimate_pdf_pages(text: &str) -> Option<u32> {
    let page_breaks = text.matches('\x0C').count();
    if page_breaks > 0 {
        Some((page_breaks + 1) as u32)
    } else {
        None
    }
}

/// Convert image to text via OCR.
fn convert_image(bytes: &[u8], options: &ConversionOptions) -> Result<ConversionResult> {
    if !options.enable_ocr {
        return Err(ClowdError::conversion(
            "OCR is disabled but required for image conversion",
        ));
    }

    let mut warnings = vec![];

    // Use built-in OCR engine
    let text = match crate::ocr::ocr_image(bytes) {
        Ok(t) => clean_whitespace(&t),
        Err(e) => {
            // Fall back to Tesseract if built-in OCR fails
            if is_tesseract_available() {
                warn!("Built-in OCR failed, trying Tesseract: {}", e);
                ocr_image_bytes_tesseract(bytes, &options.ocr_language)?
            } else {
                return Err(e);
            }
        }
    };

    if text.is_empty() {
        warnings.push("No text detected in image via OCR".to_string());
    }

    let metadata = DocumentMetadata {
        word_count: Some(count_words(&text)),
        ..Default::default()
    };

    Ok(ConversionResult {
        text,
        format: DocumentFormat::Image,
        title: None,
        metadata: Some(metadata),
        warnings,
    })
}

// ============================================================================
// OCR Availability
// ============================================================================

/// Check if OCR is available (built-in or Tesseract).
pub fn is_ocr_available() -> bool {
    crate::ocr::is_ocr_available() || is_tesseract_available()
}

/// Check if Tesseract is available on the system (legacy fallback).
pub fn is_tesseract_available() -> bool {
    Command::new("tesseract")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Get available Tesseract languages (if installed).
pub fn get_tesseract_languages() -> Result<Vec<String>> {
    let output = Command::new("tesseract")
        .arg("--list-langs")
        .output()
        .map_err(|e| ClowdError::conversion(format!("Failed to run tesseract: {}", e)))?;

    if !output.status.success() {
        return Err(ClowdError::conversion("Tesseract --list-langs failed"));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let languages: Vec<String> = stdout
        .lines()
        .skip(1) // Skip header line
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    Ok(languages)
}

// ============================================================================
// Tesseract Fallback (legacy support)
// ============================================================================

/// Perform OCR on image bytes using Tesseract (fallback).
fn ocr_image_bytes_tesseract(bytes: &[u8], language: &str) -> Result<String> {
    use std::io::Write;

    // Create a temporary file for the image
    let temp_dir = std::env::temp_dir();
    let input_path = temp_dir.join(format!("clowd_ocr_input_{}.png", std::process::id()));
    let output_base = temp_dir.join(format!("clowd_ocr_output_{}", std::process::id()));
    let output_path = temp_dir.join(format!("clowd_ocr_output_{}.txt", std::process::id()));

    // Write image bytes to temp file
    let mut file = std::fs::File::create(&input_path)
        .map_err(|e| ClowdError::conversion(format!("Failed to create temp file: {}", e)))?;
    file.write_all(bytes)
        .map_err(|e| ClowdError::conversion(format!("Failed to write temp file: {}", e)))?;
    drop(file);

    // Run Tesseract
    let result = Command::new("tesseract")
        .arg(&input_path)
        .arg(&output_base)
        .arg("-l")
        .arg(language)
        .output();

    // Clean up input file
    let _ = std::fs::remove_file(&input_path);

    let output =
        result.map_err(|e| ClowdError::conversion(format!("Failed to run tesseract: {}", e)))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let _ = std::fs::remove_file(&output_path);
        return Err(ClowdError::conversion(format!(
            "Tesseract OCR failed: {}",
            stderr
        )));
    }

    // Read the output
    let text = std::fs::read_to_string(&output_path).unwrap_or_default();

    // Clean up output file
    let _ = std::fs::remove_file(&output_path);

    Ok(text)
}

/// Perform OCR on PDF bytes using Tesseract (fallback, via pdftoppm).
fn ocr_pdf_bytes_tesseract(bytes: &[u8], language: &str) -> Result<String> {
    use std::io::Write;

    // Check if pdftoppm is available (from poppler-utils)
    let pdftoppm_available = Command::new("pdftoppm")
        .arg("-v")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);

    if !pdftoppm_available {
        return Err(ClowdError::conversion(
            "pdftoppm (poppler-utils) is not installed. Required for OCR on PDFs.",
        ));
    }

    let temp_dir = std::env::temp_dir();
    let pdf_path = temp_dir.join(format!("clowd_ocr_pdf_{}.pdf", std::process::id()));
    let img_prefix = temp_dir.join(format!("clowd_ocr_page_{}", std::process::id()));

    // Write PDF to temp file
    let mut file = std::fs::File::create(&pdf_path)
        .map_err(|e| ClowdError::conversion(format!("Failed to create temp PDF: {}", e)))?;
    file.write_all(bytes)
        .map_err(|e| ClowdError::conversion(format!("Failed to write temp PDF: {}", e)))?;
    drop(file);

    // Convert PDF pages to images using pdftoppm
    let pdftoppm_output = Command::new("pdftoppm")
        .arg("-png")
        .arg("-r")
        .arg("300") // 300 DPI for good OCR quality
        .arg(&pdf_path)
        .arg(&img_prefix)
        .output();

    // Clean up PDF
    let _ = std::fs::remove_file(&pdf_path);

    pdftoppm_output
        .map_err(|e| ClowdError::conversion(format!("Failed to run pdftoppm: {}", e)))?;

    // Find all generated page images and OCR them
    let mut all_text = String::new();

    // Read directory and find matching files
    if let Ok(entries) = std::fs::read_dir(&temp_dir) {
        let mut page_files: Vec<_> = entries
            .filter_map(|e| e.ok())
            .filter(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                name.starts_with(&format!("clowd_ocr_page_{}", std::process::id()))
                    && name.ends_with(".png")
            })
            .collect();

        // Sort by filename to maintain page order
        page_files.sort_by(|a, b| a.file_name().cmp(&b.file_name()));

        for (page_num, entry) in page_files.iter().enumerate() {
            let img_path = entry.path();
            debug!("OCR processing page {}", page_num + 1);

            // Read image and OCR it
            if let Ok(img_bytes) = std::fs::read(&img_path) {
                match ocr_image_bytes_tesseract(&img_bytes, language) {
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

            // Clean up page image
            let _ = std::fs::remove_file(&img_path);
        }
    }

    Ok(clean_whitespace(&all_text))
}

/// Convert a file to text with OCR support.
///
/// This is a convenience function that automatically enables OCR for images
/// and uses OCR as a fallback for PDFs with no extractable text.
///
/// # Example
/// ```rust,no_run
/// use clowd_core::conversion::convert_file_with_ocr;
///
/// // Convert an image file using OCR
/// let result = convert_file_with_ocr("/path/to/scanned_doc.png", "eng").unwrap();
/// println!("OCR extracted: {}", result.text);
/// ```
pub fn convert_file_with_ocr(path: impl AsRef<Path>, language: &str) -> Result<ConversionResult> {
    let path = path.as_ref();
    let format = DocumentFormat::from_path(path);

    if !format.is_supported() {
        return Err(ClowdError::conversion(format!(
            "Unsupported file format: {}",
            path.extension()
                .and_then(|e| e.to_str())
                .unwrap_or("unknown")
        )));
    }

    let bytes = std::fs::read(path)
        .map_err(|e| ClowdError::conversion(format!("Failed to read file: {}", e)))?;

    let options = ConversionOptions::default().with_language(language);
    convert_bytes_with_options(&bytes, format, &options)
}

/// Convert DOCX to plain text.
fn convert_docx(bytes: &[u8]) -> Result<ConversionResult> {
    let cursor = Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(cursor)
        .map_err(|e| ClowdError::conversion(format!("Invalid DOCX file: {}", e)))?;

    let mut text = String::new();
    let mut title = None;
    let mut warnings = vec![];

    // Read document.xml
    if let Ok(mut doc_file) = archive.by_name("word/document.xml") {
        let mut xml_content = String::new();
        doc_file
            .read_to_string(&mut xml_content)
            .map_err(|e| ClowdError::conversion(format!("Failed to read DOCX content: {}", e)))?;

        text = extract_text_from_docx_xml(&xml_content);
    } else {
        warnings.push("Could not find document.xml in DOCX".to_string());
    }

    // Try to read core.xml for metadata
    if let Ok(mut core_file) = archive.by_name("docProps/core.xml") {
        let mut xml_content = String::new();
        if core_file.read_to_string(&mut xml_content).is_ok() {
            title = extract_docx_title(&xml_content);
        }
    }

    let text = clean_whitespace(&text);

    if text.is_empty() {
        warnings.push("No text content extracted from DOCX".to_string());
    }

    let metadata = DocumentMetadata {
        word_count: Some(count_words(&text)),
        ..Default::default()
    };

    Ok(ConversionResult {
        text,
        format: DocumentFormat::Docx,
        title,
        metadata: Some(metadata),
        warnings,
    })
}

/// Extract text from DOCX XML content.
fn extract_text_from_docx_xml(xml: &str) -> String {
    let mut text = String::new();
    let mut in_text = false;
    let mut depth = 0;

    let mut reader = quick_xml::Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(quick_xml::events::Event::Start(ref e)) => {
                let name = e.local_name();
                if name.as_ref() == b"t" {
                    in_text = true;
                } else if name.as_ref() == b"p" {
                    depth += 1;
                }
            }
            Ok(quick_xml::events::Event::End(ref e)) => {
                let name = e.local_name();
                if name.as_ref() == b"t" {
                    in_text = false;
                } else if name.as_ref() == b"p" {
                    depth -= 1;
                    if depth == 0 {
                        text.push('\n');
                    }
                }
            }
            Ok(quick_xml::events::Event::Text(e)) => {
                if in_text {
                    if let Ok(t) = e.unescape() {
                        text.push_str(&t);
                    }
                }
            }
            Ok(quick_xml::events::Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    text
}

/// Extract title from DOCX core.xml.
fn extract_docx_title(xml: &str) -> Option<String> {
    let mut in_title = false;
    let mut title = String::new();

    let mut reader = quick_xml::Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(quick_xml::events::Event::Start(ref e)) => {
                if e.local_name().as_ref() == b"title" {
                    in_title = true;
                }
            }
            Ok(quick_xml::events::Event::End(ref e)) => {
                if e.local_name().as_ref() == b"title" {
                    in_title = false;
                    if !title.is_empty() {
                        return Some(title);
                    }
                }
            }
            Ok(quick_xml::events::Event::Text(e)) => {
                if in_title {
                    if let Ok(t) = e.unescape() {
                        title.push_str(&t);
                    }
                }
            }
            Ok(quick_xml::events::Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    None
}

/// Convert RTF to plain text (basic support).
fn convert_rtf(bytes: &[u8]) -> Result<ConversionResult> {
    let text = decode_text(bytes)?;
    let mut warnings = vec![];

    // Basic RTF stripping - remove control words and groups
    let extracted = strip_rtf_formatting(&text);

    if extracted.is_empty() {
        warnings.push("Limited RTF support - some content may be missing".to_string());
    }

    Ok(ConversionResult {
        text: clean_whitespace(&extracted),
        format: DocumentFormat::Rtf,
        title: None,
        metadata: None,
        warnings,
    })
}

/// Basic RTF formatting removal.
fn strip_rtf_formatting(rtf: &str) -> String {
    let mut result = String::new();
    let mut depth: i32 = 0;
    let mut chars = rtf.chars().peekable();

    while let Some(c) = chars.next() {
        match c {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            '\\' => {
                // Skip control word characters
                while let Some(&next) = chars.peek() {
                    if next.is_alphabetic() {
                        chars.next();
                    } else {
                        break;
                    }
                }
                // Skip optional numeric parameter
                while let Some(&next) = chars.peek() {
                    if next.is_ascii_digit() || next == '-' {
                        chars.next();
                    } else {
                        break;
                    }
                }
                // Skip single space after control word
                if let Some(&' ') = chars.peek() {
                    chars.next();
                }
            }
            _ if depth <= 1 => {
                result.push(c);
            }
            _ => {}
        }
    }

    result
}

/// Decode bytes to string, handling various encodings.
fn decode_text(bytes: &[u8]) -> Result<String> {
    // Check for UTF-8 BOM and strip it
    let bytes = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        &bytes[3..]
    } else {
        bytes
    };

    // Try UTF-8 first
    if let Ok(text) = std::str::from_utf8(bytes) {
        return Ok(text.to_string());
    }

    // Try UTF-16 LE (with BOM)
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let (cow, _, had_errors) = encoding_rs::UTF_16LE.decode(bytes);
        if !had_errors {
            return Ok(cow.to_string());
        }
    }

    // Try UTF-16 BE (with BOM)
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let (cow, _, had_errors) = encoding_rs::UTF_16BE.decode(bytes);
        if !had_errors {
            return Ok(cow.to_string());
        }
    }

    // Fall back to Windows-1252 (common for older docs)
    let (cow, _, _) = encoding_rs::WINDOWS_1252.decode(bytes);
    Ok(cow.to_string())
}

/// Clean up excessive whitespace.
fn clean_whitespace(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut prev_was_whitespace = false;
    let mut prev_was_newline = false;

    for c in text.chars() {
        if c == '\n' {
            if !prev_was_newline {
                result.push('\n');
                prev_was_newline = true;
            }
            prev_was_whitespace = true;
        } else if c.is_whitespace() {
            if !prev_was_whitespace {
                result.push(' ');
                prev_was_whitespace = true;
            }
        } else {
            result.push(c);
            prev_was_whitespace = false;
            prev_was_newline = false;
        }
    }

    result.trim().to_string()
}

/// Count words in text.
fn count_words(text: &str) -> u32 {
    text.split_whitespace().count() as u32
}

/// Get list of all supported file extensions.
pub fn supported_extensions() -> Vec<&'static str> {
    vec![
        "txt", "text", "md", "markdown", "html", "htm", "xhtml", "pdf", "docx", "rtf", "png",
        "jpg", "jpeg", "tiff", "tif", "bmp", "webp", "gif",
    ]
}

/// Get list of image extensions that require OCR.
pub fn ocr_extensions() -> Vec<&'static str> {
    vec!["png", "jpg", "jpeg", "tiff", "tif", "bmp", "webp", "gif"]
}

/// Check if a file extension is supported.
pub fn is_extension_supported(ext: &str) -> bool {
    DocumentFormat::from_extension(ext).is_supported()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_detection_extension() {
        assert_eq!(
            DocumentFormat::from_extension("txt"),
            DocumentFormat::PlainText
        );
        assert_eq!(
            DocumentFormat::from_extension("TXT"),
            DocumentFormat::PlainText
        );
        assert_eq!(
            DocumentFormat::from_extension("md"),
            DocumentFormat::Markdown
        );
        assert_eq!(DocumentFormat::from_extension("html"), DocumentFormat::Html);
        assert_eq!(DocumentFormat::from_extension("pdf"), DocumentFormat::Pdf);
        assert_eq!(DocumentFormat::from_extension("docx"), DocumentFormat::Docx);
        assert_eq!(
            DocumentFormat::from_extension("xyz"),
            DocumentFormat::Unknown
        );
    }

    #[test]
    fn test_format_detection_mime() {
        assert_eq!(
            DocumentFormat::from_mime("text/plain"),
            DocumentFormat::PlainText
        );
        assert_eq!(
            DocumentFormat::from_mime("application/pdf"),
            DocumentFormat::Pdf
        );
        assert_eq!(
            DocumentFormat::from_mime(
                "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
            ),
            DocumentFormat::Docx
        );
    }

    #[test]
    fn test_plain_text_conversion() {
        let bytes = b"Hello, world!\nThis is a test.";
        let result = convert_bytes(bytes, DocumentFormat::PlainText).unwrap();
        assert_eq!(result.text, "Hello, world!\nThis is a test.");
        assert_eq!(result.format, DocumentFormat::PlainText);
    }

    #[test]
    fn test_markdown_title_extraction() {
        let md = "# My Document\n\nSome content here.";
        let result = convert_bytes(md.as_bytes(), DocumentFormat::Markdown).unwrap();
        assert_eq!(result.title, Some("My Document".to_string()));
    }

    #[test]
    fn test_html_conversion() {
        let html =
            r#"<html><head><title>Test Page</title></head><body><p>Hello world!</p></body></html>"#;
        let result = convert_bytes(html.as_bytes(), DocumentFormat::Html).unwrap();
        assert!(result.text.contains("Hello world"));
        assert_eq!(result.title, Some("Test Page".to_string()));
    }

    #[test]
    fn test_clean_whitespace() {
        assert_eq!(clean_whitespace("hello   world"), "hello world");
        assert_eq!(clean_whitespace("hello\n\n\nworld"), "hello\nworld");
        assert_eq!(clean_whitespace("  hello  "), "hello");
    }

    #[test]
    fn test_count_words() {
        assert_eq!(count_words("hello world"), 2);
        assert_eq!(count_words("one two three four five"), 5);
        assert_eq!(count_words(""), 0);
    }

    #[test]
    fn test_supported_extensions() {
        let exts = supported_extensions();
        assert!(exts.contains(&"txt"));
        assert!(exts.contains(&"pdf"));
        assert!(exts.contains(&"docx"));
    }

    #[test]
    fn test_is_extension_supported() {
        assert!(is_extension_supported("txt"));
        assert!(is_extension_supported("PDF"));
        assert!(!is_extension_supported("xyz"));
    }

    #[test]
    fn test_utf8_decode() {
        let utf8 = "Hello, 世界!";
        let result = decode_text(utf8.as_bytes()).unwrap();
        assert_eq!(result, utf8);
    }

    #[test]
    fn test_utf8_bom_decode() {
        let bytes = [0xEF, 0xBB, 0xBF, b'H', b'i'];
        let result = decode_text(&bytes).unwrap();
        assert_eq!(result, "Hi");
    }

    #[test]
    fn test_image_format_detection() {
        assert_eq!(DocumentFormat::from_extension("png"), DocumentFormat::Image);
        assert_eq!(DocumentFormat::from_extension("jpg"), DocumentFormat::Image);
        assert_eq!(
            DocumentFormat::from_extension("JPEG"),
            DocumentFormat::Image
        );
        assert_eq!(
            DocumentFormat::from_extension("tiff"),
            DocumentFormat::Image
        );
        assert_eq!(DocumentFormat::from_extension("bmp"), DocumentFormat::Image);
        assert_eq!(
            DocumentFormat::from_extension("webp"),
            DocumentFormat::Image
        );
    }

    #[test]
    fn test_image_mime_detection() {
        assert_eq!(
            DocumentFormat::from_mime("image/png"),
            DocumentFormat::Image
        );
        assert_eq!(
            DocumentFormat::from_mime("image/jpeg"),
            DocumentFormat::Image
        );
        assert_eq!(
            DocumentFormat::from_mime("image/tiff"),
            DocumentFormat::Image
        );
    }

    #[test]
    fn test_requires_ocr() {
        assert!(DocumentFormat::Image.requires_ocr());
        assert!(!DocumentFormat::Pdf.requires_ocr());
        assert!(!DocumentFormat::PlainText.requires_ocr());
    }

    #[test]
    fn test_ocr_extensions() {
        let exts = ocr_extensions();
        assert!(exts.contains(&"png"));
        assert!(exts.contains(&"jpg"));
        assert!(exts.contains(&"tiff"));
        assert!(!exts.contains(&"pdf"));
    }

    #[test]
    fn test_conversion_options_default() {
        let opts = ConversionOptions::default();
        assert!(opts.enable_ocr);
        assert_eq!(opts.ocr_language, "eng");
        assert!(opts.ocr_fallback_for_pdf);
    }

    #[test]
    fn test_conversion_options_without_ocr() {
        let opts = ConversionOptions::without_ocr();
        assert!(!opts.enable_ocr);
    }

    #[test]
    fn test_conversion_options_with_language() {
        let opts = ConversionOptions::default().with_language("deu");
        assert_eq!(opts.ocr_language, "deu");
    }
}
