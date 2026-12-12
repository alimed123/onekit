use std::path::{Path, PathBuf};

use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ExtendedColorType, ImageEncoder, Rgb, RgbImage};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream};
use serde::Serialize;

use crate::error::{fail, AppResult};
use crate::tools::convert::open_image;
use crate::tools::unique_path;

const MAX_PDF_BYTES: u64 = 150 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfReport {
    pub output: String,
    pub pages: u32,
    pub bytes: u64,
}

pub fn page_count(path: &Path) -> AppResult<u32> {
    let doc = load_pdf(path)?;
    Ok(doc.get_pages().len() as u32)
}

pub fn merge_files(inputs: &[PathBuf], output: &Path) -> AppResult<PdfReport> {
    if inputs.len() < 2 {
        return Err(fail("Choose at least two PDFs to merge."));
    }
    let mut docs = Vec::new();
    for input in inputs {
        docs.push(load_pdf(input)?);
    }
    let mut merged = merge_documents(docs)?;
    save_doc(&mut merged, output)
}

pub fn split_file(input: &Path, output_dir: &Path, spec: &str) -> AppResult<Vec<PdfReport>> {
    let doc = load_pdf(input)?;
    let count = doc.get_pages().len() as u32;
    let ranges = parse_ranges(spec, count)?;
    std::fs::create_dir_all(output_dir)
        .map_err(|err| fail(format!("Could not create the output folder: {err}")))?;
    let stem = input
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("pages");
    let mut reports = Vec::new();
    for (start, end) in ranges {
        let pages: Vec<u32> = (start..=end).collect();
        let mut extracted = extract_pages(&doc, &pages)?;
        let name = if start == end {
            format!("{stem}-p{start}.pdf")
        } else {
            format!("{stem}-p{start}-{end}.pdf")
        };
        let output = unique_path(output_dir, &name);
        reports.push(save_doc(&mut extracted, &output)?);
    }
    Ok(reports)
}

pub fn images_to_pdf(inputs: &[PathBuf], output: &Path, page: &str) -> AppResult<PdfReport> {
    if inputs.is_empty() {
        return Err(fail("Drop at least one image."));
    }
    if !matches!(page, "a4" | "letter" | "match") {
        return Err(fail("Page size must be a4, letter, or match."));
    }
    let mut doc = Document::with_version("1.6");
    let pages_id = doc.try_new_object_id()?;
    let mut kids = Vec::new();
    for input in inputs {
        let page_id = push_image_page(&mut doc, pages_id, input, page)?;
        kids.push(Object::Reference(page_id));
    }
    let mut pages = Dictionary::new();
    pages.set("Type", Object::Name(b"Pages".to_vec()));
    pages.set("Count", Object::Integer(kids.len() as i64));
    pages.set("Kids", Object::Array(kids));
    doc.objects.insert(pages_id, Object::Dictionary(pages));
    let mut catalog = Dictionary::new();
    catalog.set("Type", Object::Name(b"Catalog".to_vec()));
    catalog.set("Pages", Object::Reference(pages_id));
    let catalog_id = doc.try_add_object(Object::Dictionary(catalog))?;
    doc.trailer.set("Root", Object::Reference(catalog_id));
    doc.change_producer("OneKit");
    save_doc(&mut doc, output)
}

pub fn parse_ranges(spec: &str, page_count: u32) -> AppResult<Vec<(u32, u32)>> {
    if page_count == 0 {
        return Err(fail("This PDF has no pages."));
    }
    let spec = spec.trim();
    if spec.is_empty() {
        return Err(fail("Enter a page range, like 1-3,5 or each."));
    }
    if spec.eq_ignore_ascii_case("each") || spec == "*" {
        return Ok((1..=page_count).map(|page| (page, page)).collect());
    }
    let mut ranges = Vec::new();
    for part in spec.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let (start, end) = if let Some((left, right)) = part.split_once('-') {
            (parse_page(left)?, parse_page(right)?)
        } else {
            let page = parse_page(part)?;
            (page, page)
        };
        if start == 0 || end == 0 || start > page_count || end > page_count || start > end {
            return Err(fail(format!(
                "Page range {part} is outside 1-{page_count}."
            )));
        }
        ranges.push((start, end));
    }
    if ranges.is_empty() {
        return Err(fail("Enter a page range, like 1-3,5 or each."));
    }
    Ok(ranges)
}

fn parse_page(raw: &str) -> AppResult<u32> {
    raw.trim()
        .parse::<u32>()
        .map_err(|_| fail(format!("\"{}\" is not a page number.", raw.trim())))
}

fn load_pdf(path: &Path) -> AppResult<Document> {
    let meta = std::fs::metadata(path)
        .map_err(|err| fail(format!("Could not open {}: {err}", path.display())))?;
    if meta.len() > MAX_PDF_BYTES {
        return Err(fail("That PDF is larger than 150 MB."));
    }
    let doc = Document::load(path)
        .map_err(|err| fail(format!("Could not read {}: {err}", path.display())))?;
    if doc.is_encrypted() {
        return Err(fail(format!(
            "{} is password protected. OneKit only opens PDFs without a password.",
            path.display()
        )));
    }
    Ok(doc)
}

fn save_doc(doc: &mut Document, output: &Path) -> AppResult<PdfReport> {
    if let Some(parent) = output.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    doc.save(output)
        .map_err(|err| fail(format!("Could not save {}: {err}", output.display())))?;
    let bytes = std::fs::metadata(output)?.len();
    let pages = Document::load(output)?.get_pages().len() as u32;
    Ok(PdfReport {
        output: output.display().to_string(),
        pages,
        bytes,
    })
}

fn merge_documents(docs: Vec<Document>) -> AppResult<Document> {
    let mut result = Document::with_version("1.6");
    let mut page_ids = Vec::new();
    for mut doc in docs {
        let ids: Vec<ObjectId> = doc.get_pages().values().copied().collect();
        for id in ids {
            materialize_page(&mut doc, id)?;
        }
        doc.renumber_objects_with(result.max_id.saturating_add(1));
        for id in doc.get_pages().values().copied() {
            page_ids.push(id);
        }
        for (id, object) in doc.objects {
            if id.0 > result.max_id {
                result.max_id = id.0;
            }
            result.objects.insert(id, object);
        }
    }
    if page_ids.is_empty() {
        return Err(fail("Those PDFs have no pages."));
    }
    let pages_id = result.try_new_object_id()?;
    for id in &page_ids {
        if let Ok(dict) = result.get_dictionary_mut(*id) {
            dict.set("Parent", Object::Reference(pages_id));
        }
    }
    let mut pages = Dictionary::new();
    pages.set("Type", Object::Name(b"Pages".to_vec()));
    pages.set("Count", Object::Integer(page_ids.len() as i64));
    pages.set(
        "Kids",
        Object::Array(page_ids.into_iter().map(Object::Reference).collect()),
    );
    result.objects.insert(pages_id, Object::Dictionary(pages));
    let mut catalog = Dictionary::new();
    catalog.set("Type", Object::Name(b"Catalog".to_vec()));
    catalog.set("Pages", Object::Reference(pages_id));
    let catalog_id = result.try_add_object(Object::Dictionary(catalog))?;
    result.trailer.set("Root", Object::Reference(catalog_id));
    result.prune_objects();
    result.change_producer("OneKit");
    Ok(result)
}

fn extract_pages(doc: &Document, pages: &[u32]) -> AppResult<Document> {
    let mut out = doc.clone();
    let map = out.get_pages();
    let mut ids = Vec::new();
    for page in pages {
        let id = map
            .get(page)
            .copied()
            .ok_or_else(|| fail(format!("This PDF has no page {page}.")))?;
        materialize_page(&mut out, id)?;
        ids.push(id);
    }
    let pages_id = out.try_new_object_id()?;
    for id in &ids {
        out.get_dictionary_mut(*id)?
            .set("Parent", Object::Reference(pages_id));
    }
    let mut pages_dict = Dictionary::new();
    pages_dict.set("Type", Object::Name(b"Pages".to_vec()));
    pages_dict.set("Count", Object::Integer(ids.len() as i64));
    pages_dict.set(
        "Kids",
        Object::Array(ids.into_iter().map(Object::Reference).collect()),
    );
    out.objects.insert(pages_id, Object::Dictionary(pages_dict));
    let root = out
        .trailer
        .get(b"Root")?
        .as_reference()
        .map_err(|err| fail(err.to_string()))?;
    out.get_dictionary_mut(root)?
        .set("Pages", Object::Reference(pages_id));
    out.prune_objects();
    out.change_producer("OneKit");
    Ok(out)
}

fn materialize_page(doc: &mut Document, page_id: ObjectId) -> AppResult<()> {
    for key in [b"MediaBox".as_slice(), b"CropBox", b"Rotate", b"Resources"] {
        let present = doc
            .get_dictionary(page_id)
            .map(|dict| dict.get(key).is_ok())
            .unwrap_or(false);
        if present {
            continue;
        }
        let Some(value) = inherited(doc, page_id, key) else {
            continue;
        };
        doc.get_dictionary_mut(page_id)?.set(key, value);
    }
    Ok(())
}

fn inherited(doc: &Document, mut id: ObjectId, key: &[u8]) -> Option<Object> {
    for _ in 0..32 {
        let dict = doc.get_dictionary(id).ok()?;
        if let Ok(value) = dict.get(key) {
            return Some(value.clone());
        }
        let parent = dict.get(b"Parent").ok()?;
        id = parent.as_reference().ok()?;
    }
    None
}

fn push_image_page(
    doc: &mut Document,
    pages_id: ObjectId,
    input: &Path,
    mode: &str,
) -> AppResult<ObjectId> {
    let image = open_image(input)?;
    let (page_w, page_h, draw_w, draw_h, x, y) = layout(image.width(), image.height(), mode)?;
    let jpeg = jpeg_bytes(&image)?;
    let mut image_dict = Dictionary::new();
    image_dict.set("Type", Object::Name(b"XObject".to_vec()));
    image_dict.set("Subtype", Object::Name(b"Image".to_vec()));
    image_dict.set("Width", Object::Integer(i64::from(image.width())));
    image_dict.set("Height", Object::Integer(i64::from(image.height())));
    image_dict.set("ColorSpace", Object::Name(b"DeviceRGB".to_vec()));
    image_dict.set("BitsPerComponent", Object::Integer(8));
    image_dict.set("Filter", Object::Name(b"DCTDecode".to_vec()));
    let image_id = doc.try_add_object(Object::Stream(Stream::new(image_dict, jpeg)))?;
    let content = format!("q\n{draw_w:.3} 0 0 {draw_h:.3} {x:.3} {y:.3} cm\n/Im0 Do\nQ\n");
    let mut content_dict = Dictionary::new();
    content_dict.set("Length", Object::Integer(content.len() as i64));
    let content_id = doc.try_add_object(Object::Stream(Stream::new(
        content_dict,
        content.into_bytes(),
    )))?;
    let mut xobjects = Dictionary::new();
    xobjects.set("Im0", Object::Reference(image_id));
    let mut resources = Dictionary::new();
    resources.set("XObject", Object::Dictionary(xobjects));
    let mut page = Dictionary::new();
    page.set("Type", Object::Name(b"Page".to_vec()));
    page.set("Parent", Object::Reference(pages_id));
    page.set(
        "MediaBox",
        Object::Array(vec![
            real(0.0),
            real(0.0),
            real(page_w),
            real(page_h),
        ]),
    );
    page.set("Contents", Object::Reference(content_id));
    page.set("Resources", Object::Dictionary(resources));
    Ok(doc.try_add_object(Object::Dictionary(page))?)
}

fn real(value: f32) -> Object {
    Object::Real(f64::from(value))
}

fn layout(width: u32, height: u32, mode: &str) -> AppResult<(f32, f32, f32, f32, f32, f32)> {
    if width == 0 || height == 0 {
        return Err(fail("That image has no pixels."));
    }
    match mode {
        "match" => {
            let long = u32::max(width, height) as f32;
            let scale = if long > 1600.0 { 1600.0 / long } else { 1.0 };
            let page_w = (width as f32 * scale).max(1.0);
            let page_h = (height as f32 * scale).max(1.0);
            Ok((page_w, page_h, page_w, page_h, 0.0, 0.0))
        }
        "a4" | "letter" => {
            let (page_w, page_h) = if mode == "letter" {
                (612.0, 792.0)
            } else {
                (595.28, 841.89)
            };
            let max_w = page_w - 72.0;
            let max_h = page_h - 72.0;
            let scale = (max_w / width as f32).min(max_h / height as f32);
            let draw_w = width as f32 * scale;
            let draw_h = height as f32 * scale;
            Ok((
                page_w,
                page_h,
                draw_w,
                draw_h,
                (page_w - draw_w) / 2.0,
                (page_h - draw_h) / 2.0,
            ))
        }
        _ => Err(fail("Page size must be a4, letter, or match.")),
    }
}

fn jpeg_bytes(image: &DynamicImage) -> AppResult<Vec<u8>> {
    let flat = flatten_white(image);
    let mut bytes = Vec::new();
    let encoder = JpegEncoder::new_with_quality(&mut bytes, 85);
    encoder.write_image(
        flat.as_raw(),
        flat.width(),
        flat.height(),
        ExtendedColorType::Rgb8,
    )?;
    Ok(bytes)
}

fn flatten_white(image: &DynamicImage) -> RgbImage {
    let rgba = image.to_rgba8();
    let mut output = RgbImage::new(rgba.width(), rgba.height());
    for (x, y, pixel) in rgba.enumerate_pixels() {
        let alpha = f32::from(pixel[3]) / 255.0;
        let mix = |channel: u8| -> u8 {
            (f32::from(channel) * alpha + 255.0 * (1.0 - alpha)).round() as u8
        };
        output.put_pixel(x, y, Rgb([mix(pixel[0]), mix(pixel[1]), mix(pixel[2])]));
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgb};

    fn write_image(dir: &Path, name: &str, color: [u8; 3]) -> PathBuf {
        let image: ImageBuffer<Rgb<u8>, Vec<u8>> =
            ImageBuffer::from_pixel(24, 16, Rgb(color));
        let path = dir.join(name);
        image.save(&path).unwrap();
        path
    }

    #[test]
    fn images_merge_and_split() {
        let dir = tempfile::tempdir().unwrap();
        let first = write_image(dir.path(), "a.png", [200, 30, 30]);
        let second = write_image(dir.path(), "b.png", [30, 30, 200]);
        let pdf_a = dir.path().join("a.pdf");
        let pdf_b = dir.path().join("b.pdf");
        let report_a = images_to_pdf(&[first], &pdf_a, "a4").unwrap();
        images_to_pdf(&[second], &pdf_b, "letter").unwrap();
        assert_eq!(report_a.pages, 1);
        let merged_path = dir.path().join("merged.pdf");
        let merged = merge_files(&[pdf_a.clone(), pdf_b], &merged_path).unwrap();
        assert_eq!(merged.pages, 2);
        let split_dir = dir.path().join("parts");
        let parts = split_file(&merged_path, &split_dir, "1").unwrap();
        assert_eq!(parts.len(), 1);
        assert_eq!(parts[0].pages, 1);
        let each = split_file(&merged_path, &split_dir, "each").unwrap();
        assert_eq!(each.len(), 2);
        assert!(parse_ranges("1-2,2", 2).is_ok());
        assert!(parse_ranges("9", 2).is_err());
    }
}
