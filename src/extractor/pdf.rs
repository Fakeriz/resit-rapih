use image::{DynamicImage, GrayImage, ImageFormat, RgbImage};
use lopdf::{Dictionary, Document, Object, Stream};
use std::path::Path;

const MIN_DIGITAL_ALNUM_CHARS: usize = 16;

#[derive(Debug, Clone)]
pub struct PdfExtraction {
    pub text: String,
    pub is_scanned_fallback: bool,
    pub embedded_images: Vec<DynamicImage>,
}

pub fn extract_pdf(path: &Path) -> Result<PdfExtraction, String> {
    // Layer 1: Digital text via pdf-extract, with lopdf fallback
    let mut text = pdf_extract::extract_text(path).unwrap_or_default();

    let doc = Document::load(path).map_err(|e| format!("Gagal membuka PDF: {e}"))?;

    if count_alnum(&text) < MIN_DIGITAL_ALNUM_CHARS {
        let pages: Vec<u32> = doc.get_pages().keys().copied().collect();
        if let Ok(lopdf_text) = doc.extract_text(&pages) {
            if count_alnum(&lopdf_text) > count_alnum(&text) {
                text = lopdf_text;
            }
        }
    }

    let is_scanned = count_alnum(&text) < MIN_DIGITAL_ALNUM_CHARS;

    // Extract embedded images for scanned OCR (and first-page thumbnail if present)
    let max_images = if is_scanned { 2 } else { 1 };
    let embedded_images = extract_embedded_images(&doc, max_images);

    Ok(PdfExtraction {
        text: text.trim().to_string(),
        is_scanned_fallback: is_scanned,
        embedded_images,
    })
}

fn count_alnum(text: &str) -> usize {
    text.chars().filter(|c| c.is_alphanumeric()).count()
}

pub fn extract_embedded_images(doc: &Document, max_images: usize) -> Vec<DynamicImage> {
    let mut images = Vec::new();
    let pages = doc.get_pages();

    for (_page_num, page_id) in pages.into_iter().take(2) {
        if images.len() >= max_images {
            break;
        }
        let Ok(page_dict) = doc.get_dictionary(page_id) else {
            continue;
        };
        let Some(resources) = resolve_dict(doc, page_dict, b"Resources") else {
            continue;
        };
        let Some(xobjects) = resolve_dict(doc, resources, b"XObject") else {
            continue;
        };

        for (_name, obj) in xobjects.iter() {
            if images.len() >= max_images {
                break;
            }
            let stream = match obj {
                Object::Reference(id) => match doc.get_object(*id) {
                    Ok(Object::Stream(s)) => s,
                    _ => continue,
                },
                Object::Stream(s) => s,
                _ => continue,
            };

            if !is_image_xobject(&stream.dict) {
                continue;
            }
            if let Some(img) = decode_pdf_image_stream(doc, stream) {
                // Skip tiny 1px spacer icons if there are real page images
                if img.width() >= 32 && img.height() >= 32 {
                    images.push(img);
                }
            }
        }
    }

    images
}

fn resolve_dict<'a>(
    doc: &'a Document,
    parent: &'a Dictionary,
    key: &[u8],
) -> Option<&'a Dictionary> {
    match parent.get(key).ok()? {
        Object::Dictionary(d) => Some(d),
        Object::Reference(id) => doc.get_dictionary(*id).ok(),
        _ => None,
    }
}

fn is_image_xobject(dict: &Dictionary) -> bool {
    matches!(
        dict.get(b"Subtype"),
        Ok(Object::Name(name)) if name.as_slice() == b"Image"
    )
}

fn extract_filter_names(dict: &Dictionary) -> Vec<Vec<u8>> {
    match dict.get(b"Filter") {
        Ok(Object::Name(n)) => vec![n.clone()],
        Ok(Object::Array(arr)) => arr
            .iter()
            .filter_map(|o| match o {
                Object::Name(n) => Some(n.clone()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn dict_u32(dict: &Dictionary, key: &[u8]) -> Option<u32> {
    match dict.get(key).ok()? {
        Object::Integer(v) if *v > 0 => Some(*v as u32),
        _ => None,
    }
}

fn detect_color_components(doc: &Document, dict: &Dictionary) -> usize {
    let cs_obj = match dict.get(b"ColorSpace") {
        Ok(Object::Reference(id)) => doc.get_object(*id).ok(),
        Ok(other) => Some(other),
        Err(_) => None,
    };

    match cs_obj {
        Some(Object::Name(name)) => match name.as_slice() {
            b"DeviceGray" | b"CalGray" => 1,
            b"DeviceCMYK" => 4,
            _ => 3,
        },
        Some(Object::Array(arr)) => {
            if let Some(Object::Name(first)) = arr.first() {
                match first.as_slice() {
                    b"CalGray" | b"DeviceGray" => 1,
                    b"DeviceCMYK" => 4,
                    _ => 3,
                }
            } else {
                3
            }
        }
        _ => 3,
    }
}

fn decode_pdf_image_stream(doc: &Document, stream: &Stream) -> Option<DynamicImage> {
    let filters = extract_filter_names(&stream.dict);

    // Case 1: JPEG embedded stream (DCTDecode)
    if filters.iter().any(|f| f.as_slice() == b"DCTDecode") {
        let raw_jpeg = if filters.len() > 1 && filters[0].as_slice() == b"FlateDecode" {
            stream.decompressed_content().ok()?
        } else {
            stream.content.clone()
        };
        return image::load_from_memory_with_format(&raw_jpeg, ImageFormat::Jpeg)
            .or_else(|_| image::load_from_memory(&raw_jpeg))
            .ok();
    }

    // Case 2: FlateDecode or raw uncompressed pixel raster
    if filters.is_empty() || filters.iter().all(|f| f.as_slice() == b"FlateDecode") {
        let width = dict_u32(&stream.dict, b"Width")?;
        let height = dict_u32(&stream.dict, b"Height")?;
        let bpc = dict_u32(&stream.dict, b"BitsPerComponent").unwrap_or(8);
        if bpc != 8 {
            return None;
        }

        let pixels = if filters.is_empty() {
            stream.content.clone()
        } else {
            stream.decompressed_content().ok()?
        };

        let comps = detect_color_components(doc, &stream.dict);
        let expected = (width as usize)
            .checked_mul(height as usize)?
            .checked_mul(comps)?;
        if pixels.len() < expected {
            return None;
        }

        return match comps {
            1 => GrayImage::from_raw(width, height, pixels[..expected].to_vec())
                .map(DynamicImage::ImageLuma8),
            3 => RgbImage::from_raw(width, height, pixels[..expected].to_vec())
                .map(DynamicImage::ImageRgb8),
            4 => {
                let mut rgb = Vec::with_capacity((width * height * 3) as usize);
                for chunk in pixels[..expected].as_chunks::<4>().0 {
                    let c = chunk[0] as f32 / 255.0;
                    let m = chunk[1] as f32 / 255.0;
                    let y = chunk[2] as f32 / 255.0;
                    let k = chunk[3] as f32 / 255.0;
                    let r = ((1.0 - c) * (1.0 - k) * 255.0).round() as u8;
                    let g = ((1.0 - m) * (1.0 - k) * 255.0).round() as u8;
                    let b = ((1.0 - y) * (1.0 - k) * 255.0).round() as u8;
                    rgb.extend_from_slice(&[r, g, b]);
                }
                RgbImage::from_raw(width, height, rgb).map(DynamicImage::ImageRgb8)
            }
            _ => None,
        };
    }

    None
}
