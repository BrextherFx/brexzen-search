//! Pure-Rust universal document parser supporting PDF text/metadata extraction,
//! Microsoft Word (`.docx`, legacy binary `.doc`), OpenDocument (`.odt`, `.ods`, `.odp`),
//! Rich Text (`.rtf`), Microsoft Excel & spreadsheets (`.xlsx`, `.xlsm`, `.xlsb`, `.xls`, `.csv`, `.tsv`),
//! PowerPoint (`.pptx`, `.ppt`), EPUB e-books (`.epub`), Markdown, JSON, XML, and plain/code text.

use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::path::Path;

use anyhow::{bail, Context};
use calamine::{open_workbook_auto, Data, Reader};
use cfb::CompoundFile;
use flate2::read::ZlibDecoder;
use roxmltree::{Document as XmlDoc, Node};
use serde::{Deserialize, Serialize};
use url::Url;
use zip::ZipArchive;

use crate::parsing::MarkdownRenderer;

const MAX_FILE_READ_BYTES: u64 = 48 * 1024 * 1024;
const MAX_ZIP_ENTRY_BYTES: usize = 16 * 1024 * 1024;
const MAX_SHEET_ROWS: usize = 4000;
const MAX_SHEET_COLS: usize = 100;
const MAX_BLOCKS: usize = 4000;
const MAX_RAW_TEXT_CHARS: usize = 120_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DocumentCategory {
    Pdf,
    Word,
    Spreadsheet,
    Presentation,
    Ebook,
    Markdown,
    CodeOrData,
    Text,
    Image,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentBlock {
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub html: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub items: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rows: Option<Vec<Vec<String>>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentSheet {
    pub name: String,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub total_rows: usize,
    pub total_cols: usize,
    pub truncated: bool,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub formulas: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentSlide {
    pub number: usize,
    pub title: String,
    pub body: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedDocument {
    pub path: String,
    pub file_url: String,
    pub file_name: String,
    pub extension: String,
    pub category: DocumentCategory,
    pub format_label: String,
    pub title: String,
    pub author: Option<String>,
    pub size_bytes: u64,
    pub word_count: usize,
    pub page_or_sheet_count: usize,
    pub blocks: Vec<DocumentBlock>,
    pub sheets: Vec<DocumentSheet>,
    pub slides: Vec<DocumentSlide>,
    pub raw_text: String,
    pub markdown_html: Option<String>,
    pub warning: Option<String>,
}

/// Returns true for local non-browser document extensions routed to `search://doc?path=...`.
pub fn is_document_viewer_extension(ext: &str) -> bool {
    matches!(
        ext.trim().trim_start_matches('.').to_ascii_lowercase().as_str(),
        "doc"
            | "docx"
            | "docm"
            | "odt"
            | "rtf"
            | "xls"
            | "xlsx"
            | "xlsm"
            | "xlsb"
            | "xla"
            | "xlam"
            | "ods"
            | "csv"
            | "tsv"
            | "ppt"
            | "pptx"
            | "pptm"
            | "odp"
            | "epub"
            | "md"
            | "markdown"
            | "txt"
            | "log"
            | "json"
            | "jsonl"
            | "yaml"
            | "yml"
            | "toml"
            | "ini"
            | "conf"
            | "env"
            | "sql"
            | "xml"
            | "rs"
            | "ts"
            | "tsx"
            | "js"
            | "jsx"
            | "py"
            | "java"
            | "kt"
            | "go"
            | "c"
            | "cpp"
            | "h"
            | "hpp"
            | "cs"
            | "css"
            | "scss"
            | "sh"
            | "ps1"
            | "bat"
            | "srt"
            | "vtt"
    )
}

/// Returns true for formats best rendered directly inside the browser engine (`file:///`), such as PDF/HTML/images.
pub fn is_native_browser_file_extension(ext: &str) -> bool {
    matches!(
        ext.trim().trim_start_matches('.').to_ascii_lowercase().as_str(),
        "pdf" | "html" | "htm" | "mhtml" | "svg" | "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" | "mp4" | "webm" | "mp3" | "wav"
    )
}

/// Converts a local file path into `search://doc?path=...` (or `file:///` for native PDFs/HTML/media).
pub fn target_url_for_local_file(path: &Path) -> Option<String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if is_native_browser_file_extension(&ext) {
        return Url::from_file_path(path).ok().map(|u| u.to_string());
    }
    Some(build_document_route(path))
}

pub fn build_document_route(path: &Path) -> String {
    let encoded: String =
        url::form_urlencoded::byte_serialize(path.to_string_lossy().as_bytes()).collect();
    format!("search://doc?path={encoded}")
}

pub fn extract_document_path_from_route(route: &str) -> Option<String> {
    let parsed = Url::parse(route).ok()?;
    if parsed.scheme().eq_ignore_ascii_case("search") {
        let host = parsed.host_str().unwrap_or("").to_ascii_lowercase();
        if host == "doc" || host == "documents" {
            for (k, v) in parsed.query_pairs() {
                if k == "path" && !v.trim().is_empty() {
                    return Some(v.into_owned());
                }
            }
        }
    }
    None
}

/// Parses any supported file cleanly into structured blocks, sheets, slides, or text.
pub fn parse_document(path: &Path) -> anyhow::Result<ParsedDocument> {
    let meta = std::fs::metadata(path)
        .with_context(|| format!("Unable to open document at {}", path.display()))?;
    if !meta.is_file() {
        bail!("Path is not a regular file: {}", path.display());
    }
    if meta.len() > MAX_FILE_READ_BYTES {
        bail!(
            "Document exceeds maximum supported size ({} MB).",
            MAX_FILE_READ_BYTES / (1024 * 1024)
        );
    }

    let bytes = std::fs::read(path)?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Document")
        .to_string();
    let file_url = Url::from_file_path(path)
        .map(|u| u.to_string())
        .unwrap_or_default();

    let mut doc = ParsedDocument {
        path: path.to_string_lossy().into_owned(),
        file_url,
        file_name: file_name.clone(),
        extension: ext.clone(),
        category: DocumentCategory::Unknown,
        format_label: if ext.is_empty() {
            "Document".to_string()
        } else {
            ext.to_ascii_uppercase()
        },
        title: file_name,
        author: None,
        size_bytes: meta.len(),
        word_count: 0,
        page_or_sheet_count: 1,
        blocks: Vec::new(),
        sheets: Vec::new(),
        slides: Vec::new(),
        raw_text: String::new(),
        markdown_html: None,
        warning: None,
    };

    match ext.as_str() {
        "pdf" => {
            doc.category = DocumentCategory::Pdf;
            doc.format_label = "PDF Document".into();
            parse_pdf_into(&bytes, &mut doc);
        }
        "xlsx" | "xlsm" | "xlsb" | "xls" | "xla" | "xlam" | "ods" => {
            doc.category = DocumentCategory::Spreadsheet;
            doc.format_label = match ext.as_str() {
                "ods" => "OpenDocument Sheet",
                "xls" => "Excel 97–2003 Workbook",
                "xlsb" => "Excel Binary Workbook",
                _ => "Excel Spreadsheet",
            }
            .into();
            parse_calamine_workbook(path, &bytes, &mut doc);
        }
        "csv" | "tsv" => {
            doc.category = DocumentCategory::Spreadsheet;
            doc.format_label = if ext == "tsv" {
                "TSV Spreadsheet".into()
            } else {
                "CSV Spreadsheet".into()
            };
            parse_delimited_sheet(&bytes, ext == "tsv", &mut doc);
        }
        "docx" | "docm" => {
            doc.category = DocumentCategory::Word;
            doc.format_label = "Word Document (.docx)".into();
            parse_docx_into(&bytes, &mut doc)?;
        }
        "doc" => {
            doc.category = DocumentCategory::Word;
            doc.format_label = "Word Document (.doc)".into();
            parse_legacy_doc_into(&bytes, &mut doc);
        }
        "odt" => {
            doc.category = DocumentCategory::Word;
            doc.format_label = "OpenDocument Text".into();
            parse_odt_into(&bytes, &mut doc)?;
        }
        "rtf" => {
            doc.category = DocumentCategory::Word;
            doc.format_label = "Rich Text Format".into();
            parse_rtf_into(&bytes, &mut doc);
        }
        "pptx" | "pptm" => {
            doc.category = DocumentCategory::Presentation;
            doc.format_label = "PowerPoint Deck (.pptx)".into();
            parse_pptx_into(&bytes, &mut doc)?;
        }
        "ppt" => {
            doc.category = DocumentCategory::Presentation;
            doc.format_label = "PowerPoint 97–2003 (.ppt)".into();
            parse_legacy_ppt_into(&bytes, &mut doc);
        }
        "odp" => {
            doc.category = DocumentCategory::Presentation;
            doc.format_label = "OpenDocument Presentation".into();
            parse_odp_into(&bytes, &mut doc)?;
        }
        "epub" => {
            doc.category = DocumentCategory::Ebook;
            doc.format_label = "EPUB E-Book".into();
            parse_epub_into(&bytes, &mut doc)?;
        }
        "md" | "markdown" => {
            doc.category = DocumentCategory::Markdown;
            doc.format_label = "Markdown".into();
            let text = decode_text_smart(&bytes);
            doc.markdown_html = Some(MarkdownRenderer::render_body(&text));
            doc.raw_text = clamp_raw_text(&text);
        }
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "ico" | "svg" => {
            doc.category = DocumentCategory::Image;
            doc.format_label = format!("{} Image", ext.to_ascii_uppercase());
            if ext == "svg" {
                doc.raw_text = clamp_raw_text(&decode_text_smart(&bytes));
            }
        }
        _ => parse_fallback_or_sniff(&bytes, &ext, &mut doc),
    }

    if doc.category == DocumentCategory::Spreadsheet && !doc.sheets.is_empty() {
        crate::excel_eval::populate_missing_formula_values(&mut doc.sheets);
        if matches!(ext.as_str(), "csv" | "tsv") {
            for sh in &mut doc.sheets {
                for (key, formula) in &sh.formulas {
                    if let Some((rs, cs)) = key.split_once(',') {
                        if let (Ok(r), Ok(c)) = (rs.parse::<usize>(), cs.parse::<usize>()) {
                            if let Some(cell) = sh.rows.get_mut(r).and_then(|row| row.get_mut(c)) {
                                if cell.trim().is_empty() {
                                    *cell = formula.clone();
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    finalize_stats(&mut doc);
    Ok(doc)
}

fn finalize_stats(doc: &mut ParsedDocument) {
    if doc.raw_text.is_empty() {
        let mut buf = String::new();
        for b in &doc.blocks {
            if let Some(t) = &b.text {
                buf.push_str(t);
                buf.push('\n');
            }
            if let Some(items) = &b.items {
                for it in items {
                    buf.push_str("• ");
                    buf.push_str(it);
                    buf.push('\n');
                }
            }
            if let Some(rows) = &b.rows {
                for r in rows {
                    buf.push_str(&r.join(" | "));
                    buf.push('\n');
                }
            }
        }
        for sh in &doc.sheets {
            buf.push_str(&format!("[Sheet: {}]\n", sh.name));
            for r in sh.rows.iter().take(200) {
                buf.push_str(&r.join("\t"));
                buf.push('\n');
            }
        }
        for sl in &doc.slides {
            buf.push_str(&format!("[Slide {}: {}]\n", sl.number, sl.title));
            for line in &sl.body {
                buf.push_str(line);
                buf.push('\n');
            }
            if let Some(n) = &sl.notes {
                buf.push_str("Notes: ");
                buf.push_str(n);
                buf.push('\n');
            }
        }
        doc.raw_text = clamp_raw_text(&buf);
    }
    doc.word_count = doc.raw_text.split_whitespace().count();
}

fn clamp_raw_text(s: &str) -> String {
    if s.chars().count() <= MAX_RAW_TEXT_CHARS {
        return s.to_string();
    }
    let mut out: String = s.chars().take(MAX_RAW_TEXT_CHARS).collect();
    out.push_str("\n…");
    out
}

fn decode_text_smart(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(&bytes[3..]).into_owned();
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.to_string();
    }
    bytes.iter().map(|&b| cp1252_byte_to_char(b)).collect()
}

fn cp1252_byte_to_char(b: u8) -> char {
    match b {
        0x80 => '€',
        0x82 => '‚',
        0x83 => 'ƒ',
        0x84 => '„',
        0x85 => '…',
        0x86 => '†',
        0x87 => '‡',
        0x88 => 'ˆ',
        0x89 => '‰',
        0x8A => 'Š',
        0x8B => '‹',
        0x8C => 'Œ',
        0x8E => 'Ž',
        0x91 => '‘',
        0x92 => '’',
        0x93 => '“',
        0x94 => '”',
        0x95 => '•',
        0x96 => '–',
        0x97 => '—',
        0x98 => '˜',
        0x99 => '™',
        0x9A => 'š',
        0x9B => '›',
        0x9C => 'œ',
        0x9E => 'ž',
        0x9F => 'Ÿ',
        _ => b as char,
    }
}

fn read_zip_entry_string(archive: &mut ZipArchive<Cursor<&[u8]>>, name: &str) -> Option<String> {
    let mut file = archive.by_name(name).ok()?;
    let limit = (file.size() as usize).min(MAX_ZIP_ENTRY_BYTES);
    let mut buf = Vec::with_capacity(limit);
    let mut handle = file.by_ref().take(MAX_ZIP_ENTRY_BYTES as u64);
    handle.read_to_end(&mut buf).ok()?;
    Some(decode_text_smart(&buf))
}

fn col_index_to_letters(mut idx: usize) -> String {
    let mut chars = Vec::new();
    loop {
        chars.push((b'A' + (idx % 26) as u8) as char);
        if idx < 26 {
            break;
        }
        idx = idx / 26 - 1;
    }
    chars.into_iter().rev().collect()
}

fn format_cell_value(cell: &Data) -> String {
    match cell {
        Data::Empty => String::new(),
        Data::String(s) => s.trim_end_matches('\r').to_string(),
        Data::Int(v) => v.to_string(),
        Data::Float(v) => {
            if (v.fract()).abs() < 1e-9 && v.abs() < 1e15 {
                format!("{:.0}", v)
            } else {
                let s = format!("{v}");
                s
            }
        }
        Data::Bool(b) => if *b { "TRUE" } else { "FALSE" }.to_string(),
        Data::DateTime(dt) => dt.to_string(),
        Data::DateTimeIso(s) | Data::DurationIso(s) => s.clone(),
        Data::Error(e) => format!("#{e:?}"),
    }
}

fn parse_calamine_workbook(path: &Path, _bytes: &[u8], doc: &mut ParsedDocument) {
    match open_workbook_auto(path) {
        Ok(mut wb) => {
            let names = wb.sheet_names();
            doc.page_or_sheet_count = names.len().max(1);
            for name in names {
                let val_range = wb.worksheet_range(&name).ok();
                let frm_range = wb.worksheet_formula(&name).ok();
                if val_range.is_none() && frm_range.is_none() {
                    continue;
                }

                let mut formulas: HashMap<String, String> = HashMap::new();
                let mut max_r: usize = 0;
                let mut max_c: usize = 1;

                if let Some(ref vr) = val_range {
                    let (sr, sc) = vr.start().unwrap_or((0, 0));
                    let (hr, hc) = vr.get_size();
                    max_r = max_r.max(sr as usize + hr);
                    max_c = max_c.max(sc as usize + hc);
                }

                if let Some(ref fr) = frm_range {
                    let (sr, sc) = fr.start().unwrap_or((0, 0));
                    let (hr, hc) = fr.get_size();
                    max_r = max_r.max(sr as usize + hr);
                    max_c = max_c.max(sc as usize + hc);
                    for (dr, r_cells) in fr.rows().enumerate() {
                        let abs_r = sr as usize + dr;
                        if abs_r >= MAX_SHEET_ROWS {
                            break;
                        }
                        for (dc, f_text) in r_cells.iter().enumerate() {
                            let abs_c = sc as usize + dc;
                            if abs_c >= MAX_SHEET_COLS {
                                break;
                            }
                            let trimmed = f_text.trim();
                            if !trimmed.is_empty() {
                                let normalized = if trimmed.starts_with('=') {
                                    trimmed.to_string()
                                } else {
                                    format!("={trimmed}")
                                };
                                formulas.insert(format!("{abs_r},{abs_c}"), normalized);
                            }
                        }
                    }
                }

                let take_rows = max_r.min(MAX_SHEET_ROWS);
                let take_cols = max_c.min(MAX_SHEET_COLS).max(1);
                let truncated = max_r > MAX_SHEET_ROWS || max_c > MAX_SHEET_COLS;
                let headers: Vec<String> = (0..take_cols).map(col_index_to_letters).collect();
                let mut rows = vec![vec![String::new(); take_cols]; take_rows];

                if let Some(vr) = val_range {
                    let (sr, sc) = vr.start().unwrap_or((0, 0));
                    for (dr, r_cells) in vr.rows().enumerate() {
                        let abs_r = sr as usize + dr;
                        if abs_r >= take_rows {
                            break;
                        }
                        for (dc, cell) in r_cells.iter().enumerate() {
                            let abs_c = sc as usize + dc;
                            if abs_c >= take_cols {
                                break;
                            }
                            rows[abs_r][abs_c] = format_cell_value(cell);
                        }
                    }
                }

                doc.sheets.push(DocumentSheet {
                    name,
                    headers,
                    rows,
                    total_rows: max_r,
                    total_cols: max_c,
                    truncated,
                    formulas,
                });
            }
            if doc.sheets.is_empty() {
                doc.warning = Some("Workbook opened, but no worksheet cells were found.".into());
            }
        }
        Err(err) => {
            doc.warning = Some(format!("Could not parse spreadsheet: {err}"));
        }
    }
}

fn detect_delimiter(sample: &str, force_tab: bool) -> char {
    if force_tab {
        return '\t';
    }
    let first_lines: Vec<&str> = sample.lines().take(5).collect();
    let counts = |d: char| -> usize {
        first_lines
            .iter()
            .map(|l| l.chars().filter(|&c| c == d).count())
            .sum()
    };
    let tabs = counts('\t');
    let commas = counts(',');
    let semis = counts(';');
    if tabs > commas && tabs >= semis {
        '\t'
    } else if semis > commas {
        ';'
    } else {
        ','
    }
}

fn parse_delimited_sheet(bytes: &[u8], force_tab: bool, doc: &mut ParsedDocument) {
    let text = decode_text_smart(bytes);
    let delim = detect_delimiter(&text, force_tab);
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut cur_row: Vec<String> = Vec::new();
    let mut cur_cell = String::new();
    let mut in_quotes = false;
    let mut chars = text.chars().peekable();

    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    cur_cell.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                cur_cell.push(c);
            }
        } else if c == '"' {
            in_quotes = true;
        } else if c == delim {
            if cur_row.len() < MAX_SHEET_COLS {
                cur_row.push(std::mem::take(&mut cur_cell));
            } else {
                cur_cell.clear();
            }
        } else if c == '\r' || c == '\n' {
            if c == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            if cur_row.len() < MAX_SHEET_COLS {
                cur_row.push(std::mem::take(&mut cur_cell));
            } else {
                cur_cell.clear();
            }
            if rows.len() < MAX_SHEET_ROWS && !(cur_row.len() == 1 && cur_row[0].is_empty()) {
                rows.push(std::mem::take(&mut cur_row));
            } else {
                cur_row.clear();
            }
        } else {
            cur_cell.push(c);
        }
    }
    if !cur_cell.is_empty() || !cur_row.is_empty() {
        if cur_row.len() < MAX_SHEET_COLS {
            cur_row.push(cur_cell);
        }
        if rows.len() < MAX_SHEET_ROWS {
            rows.push(cur_row);
        }
    }

    let max_cols = rows.iter().map(|r| r.len()).max().unwrap_or(1).max(1);
    for r in &mut rows {
        while r.len() < max_cols {
            r.push(String::new());
        }
    }
    let mut formulas = HashMap::new();
    for (r_idx, r) in rows.iter_mut().enumerate() {
        for (c_idx, cell) in r.iter_mut().enumerate() {
            let t = cell.trim();
            let looks_formula = t.starts_with('=')
                && t.len() > 1
                && !t.starts_with("==")
                && (t[1..]
                    .trim_start()
                    .chars()
                    .next()
                    .map(|ch| ch.is_ascii_digit() || ch == '(' || ch == '-' || ch == '+')
                    .unwrap_or(false)
                    || t[1..].contains(['(', '+', '-', '*', '/', '=', '<', '>', '&', ':', '!']));
            if looks_formula {
                formulas.insert(format!("{r_idx},{c_idx}"), t.to_string());
                cell.clear();
            }
        }
    }
    let total_rows = rows.len();
    let headers: Vec<String> = (0..max_cols).map(col_index_to_letters).collect();
    doc.page_or_sheet_count = 1;
    doc.sheets.push(DocumentSheet {
        name: doc.file_name.clone(),
        headers,
        rows,
        total_rows,
        total_cols: max_cols,
        truncated: total_rows >= MAX_SHEET_ROWS,
        formulas,
    });
}

fn read_core_metadata(archive: &mut ZipArchive<Cursor<&[u8]>>, doc: &mut ParsedDocument) {
    if let Some(core_xml) = read_zip_entry_string(archive, "docProps/core.xml") {
        if let Ok(xml) = XmlDoc::parse(&core_xml) {
            for node in xml.descendants() {
                if node.is_element() {
                    let name = node.tag_name().name();
                    let val = node.text().map(str::trim).unwrap_or("");
                    if !val.is_empty() {
                        if name == "title" {
                            doc.title = val.to_string();
                        } else if name == "creator" && doc.author.is_none() {
                            doc.author = Some(val.to_string());
                        }
                    }
                }
            }
        }
    }
}

fn push_block(blocks: &mut Vec<DocumentBlock>, b: DocumentBlock) {
    if blocks.len() < MAX_BLOCKS {
        blocks.push(b);
    }
}

fn parse_docx_paragraph(node: Node<'_, '_>) -> (String, String, Option<String>, bool) {
    let mut style_val = String::new();
    let mut is_list = false;
    let mut plain = String::new();
    let mut rich_html = String::new();

    for child in node.children() {
        if !child.is_element() {
            continue;
        }
        let cname = child.tag_name().name();
        if cname == "pPr" {
            for prop in child.children() {
                if prop.tag_name().name() == "pStyle" {
                    if let Some(v) = prop.attributes().find(|a| a.name() == "val").map(|a| a.value()) {
                        style_val = v.to_ascii_lowercase();
                    }
                } else if prop.tag_name().name() == "numPr" {
                    is_list = true;
                }
            }
        } else if cname == "r" || cname == "hyperlink" {
            let runs: Vec<Node<'_, '_>> = if cname == "hyperlink" {
                child.children().filter(|c| c.tag_name().name() == "r").collect()
            } else {
                vec![child]
            };
            for r in runs {
                let mut bold = false;
                let mut italic = false;
                let mut r_text = String::new();
                for rc in r.children() {
                    match rc.tag_name().name() {
                        "rPr" => {
                            for rp in rc.children() {
                                match rp.tag_name().name() {
                                    "b" => bold = rp.attribute("val").map(|v| v != "0" && v != "false").unwrap_or(true),
                                    "i" => italic = rp.attribute("val").map(|v| v != "0" && v != "false").unwrap_or(true),
                                    _ => {}
                                }
                            }
                        }
                        "t" => {
                            if let Some(t) = rc.text() {
                                r_text.push_str(t);
                            }
                        }
                        "tab" => r_text.push('\t'),
                        "br" => {
                            plain.push('\n');
                            rich_html.push_str("<br/>");
                        }
                        _ => {}
                    }
                }
                if !r_text.is_empty() {
                    plain.push_str(&r_text);
                    let esc = html_escape::encode_text(&r_text);
                    let wrapped = match (bold, italic) {
                        (true, true) => format!("<strong><em>{esc}</em></strong>"),
                        (true, false) => format!("<strong>{esc}</strong>"),
                        (false, true) => format!("<em>{esc}</em>"),
                        _ => esc.into_owned(),
                    };
                    rich_html.push_str(&wrapped);
                }
            }
        }
    }

    let kind = if is_list {
        "list_item"
    } else if style_val.contains("heading1") || style_val == "title" {
        "h1"
    } else if style_val.contains("heading2") || style_val == "subtitle" {
        "h2"
    } else if style_val.contains("heading") {
        "h3"
    } else if style_val.contains("quote") {
        "quote"
    } else {
        "p"
    }
    .to_string();

    let html_opt = if rich_html.contains("<strong>") || rich_html.contains("<em>") || rich_html.contains("<br/>") {
        Some(rich_html)
    } else {
        None
    };

    (kind, plain, html_opt, is_list)
}

fn parse_docx_into(bytes: &[u8], doc: &mut ParsedDocument) -> anyhow::Result<()> {
    let mut archive = ZipArchive::new(Cursor::new(bytes))?;
    read_core_metadata(&mut archive, doc);

    let xml_str = read_zip_entry_string(&mut archive, "word/document.xml")
        .context("Missing word/document.xml inside DOCX archive")?;
    let xml = XmlDoc::parse(&xml_str)?;
    let body = xml
        .descendants()
        .find(|n| n.is_element() && n.tag_name().name() == "body")
        .context("DOCX document missing body element")?;

    let mut pending_list: Vec<String> = Vec::new();
    let flush_list = |blocks: &mut Vec<DocumentBlock>, list: &mut Vec<String>| {
        if !list.is_empty() {
            push_block(
                blocks,
                DocumentBlock {
                    kind: "list".into(),
                    text: None,
                    html: None,
                    items: Some(std::mem::take(list)),
                    rows: None,
                },
            );
        }
    };

    for child in body.children() {
        if !child.is_element() {
            continue;
        }
        match child.tag_name().name() {
            "p" => {
                let (kind, plain, html, is_list) = parse_docx_paragraph(child);
                let trimmed = plain.trim();
                if trimmed.is_empty() {
                    flush_list(&mut doc.blocks, &mut pending_list);
                    continue;
                }
                if is_list {
                    pending_list.push(trimmed.to_string());
                } else {
                    flush_list(&mut doc.blocks, &mut pending_list);
                    push_block(
                        &mut doc.blocks,
                        DocumentBlock {
                            kind,
                            text: Some(trimmed.to_string()),
                            html,
                            items: None,
                            rows: None,
                        },
                    );
                }
            }
            "tbl" => {
                flush_list(&mut doc.blocks, &mut pending_list);
                let mut rows = Vec::new();
                for tr in child.children().filter(|n| n.tag_name().name() == "tr") {
                    let mut row = Vec::new();
                    for tc in tr.children().filter(|n| n.tag_name().name() == "tc") {
                        let mut cell_parts = Vec::new();
                        for p in tc.descendants().filter(|n| n.tag_name().name() == "p") {
                            let (_, txt, _, _) = parse_docx_paragraph(p);
                            let t = txt.trim();
                            if !t.is_empty() {
                                cell_parts.push(t.to_string());
                            }
                        }
                        row.push(cell_parts.join("\n"));
                    }
                    if !row.is_empty() {
                        rows.push(row);
                    }
                }
                if !rows.is_empty() {
                    push_block(
                        &mut doc.blocks,
                        DocumentBlock {
                            kind: "table".into(),
                            text: None,
                            html: None,
                            items: None,
                            rows: Some(rows),
                        },
                    );
                }
            }
            _ => {}
        }
    }
    flush_list(&mut doc.blocks, &mut pending_list);
    Ok(())
}

fn parse_legacy_doc_into(bytes: &[u8], doc: &mut ParsedDocument) {
    // Handle misnamed files saved with .doc extension (very common for exports!)
    if bytes.starts_with(b"PK\x03\x04") {
        doc.format_label = "Word Document (DOCX)".into();
        if parse_docx_into(bytes, doc).is_ok() {
            return;
        }
    }
    let trim_start = bytes
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .unwrap_or(0);
    if bytes[trim_start..].starts_with(b"{\\rtf") {
        doc.format_label = "Rich Text (.doc)".into();
        parse_rtf_into(bytes, doc);
        return;
    }
    let prefix_low = String::from_utf8_lossy(&bytes[trim_start..bytes.len().min(trim_start + 128)])
        .to_ascii_lowercase();
    if prefix_low.contains("<html") || prefix_low.contains("<!doctype html") || prefix_low.contains("mime-version:") {
        doc.format_label = "HTML Word Export (.doc)".into();
        let text = strip_html_tags(&decode_text_smart(bytes));
        populate_text_blocks(&text, &mut doc.blocks);
        return;
    }

    // Standard OLE2 Compound File (.doc)
    if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]) {
        if let Ok(mut cf) = CompoundFile::open(Cursor::new(bytes)) {
            let word_bytes = read_cfb_stream(&mut cf, "/WordDocument")
                .or_else(|| read_cfb_stream(&mut cf, "WordDocument"));
            if let Some(wd) = word_bytes {
                let table_name = if wd.len() > 12 {
                    let flags = u16::from_le_bytes([wd[10], wd[11]]);
                    if (flags & 0x0200) != 0 {
                        "1Table"
                    } else {
                        "0Table"
                    }
                } else {
                    "1Table"
                };
                let tbl = read_cfb_stream(&mut cf, &format!("/{table_name}"))
                    .or_else(|| read_cfb_stream(&mut cf, table_name));

                if let Some(extracted) = tbl
                    .as_deref()
                    .and_then(|t| extract_word97_piece_table(&wd, t))
                    .or_else(|| extract_word_fallback_text(&wd))
                {
                    populate_word_legacy_blocks(&extracted, &mut doc.blocks);
                    return;
                }
            }
        }
    }

    // Last-resort clean text scan
    let fallback = extract_word_fallback_text(bytes).unwrap_or_else(|| decode_text_smart(bytes));
    populate_word_legacy_blocks(&fallback, &mut doc.blocks);
    doc.warning = Some("Opened legacy binary .doc using text extraction fallback.".into());
}

fn read_cfb_stream<R: Read + std::io::Seek>(cf: &mut CompoundFile<R>, path: &str) -> Option<Vec<u8>> {
    let stream = cf.open_stream(path).ok()?;
    let mut buf = Vec::new();
    stream.take(MAX_FILE_READ_BYTES).read_to_end(&mut buf).ok()?;
    Some(buf)
}

fn extract_word97_piece_table(wd: &[u8], tbl: &[u8]) -> Option<String> {
    if wd.len() < 512 {
        return None;
    }
    let w_ident = u16::from_le_bytes([wd[0], wd[1]]);
    if w_ident != 0xA5EC {
        return None;
    }
    // FIB csw -> fibRgW -> cslw -> fibRgLw -> cbRgFcLcb (MS-DOC 2.5.1)
    let mut off = 32usize;
    let csw = u16::from_le_bytes([wd[off], wd[off + 1]]) as usize;
    off += 2 + csw * 2;
    if off + 2 > wd.len() {
        return None;
    }
    let cslw = u16::from_le_bytes([wd[off], wd[off + 1]]) as usize;
    off += 2 + cslw * 4;
    if off + 2 > wd.len() {
        return None;
    }
    let cb_fc_lcb = u16::from_le_bytes([wd[off], wd[off + 1]]) as usize;
    off += 2;
    // fcClx / lcbClx sit at index 66/67 inside FibRgFcLcb97 (byte pair index 33 * 8 = +264)
    let clx_off = off + 264;
    if cb_fc_lcb < 34 || clx_off + 8 > wd.len() {
        return None;
    }
    let fc_clx = u32::from_le_bytes(wd[clx_off..clx_off + 4].try_into().ok()?) as usize;
    let lcb_clx = u32::from_le_bytes(wd[clx_off + 4..clx_off + 8].try_into().ok()?) as usize;
    if fc_clx >= tbl.len() || lcb_clx == 0 || fc_clx + lcb_clx > tbl.len() {
        return None;
    }
    let clx = &tbl[fc_clx..fc_clx + lcb_clx];
    let mut pos = 0usize;
    while pos < clx.len() {
        let clxt = clx[pos];
        if clxt == 1 {
            if pos + 3 > clx.len() {
                break;
            }
            let cb = u16::from_le_bytes([clx[pos + 1], clx[pos + 2]]) as usize;
            pos += 3 + cb;
        } else if clxt == 2 {
            if pos + 5 > clx.len() {
                break;
            }
            let lcb = u32::from_le_bytes(clx[pos + 1..pos + 5].try_into().ok()?) as usize;
            let pcd_start = pos + 5;
            if pcd_start + lcb > clx.len() || lcb < 4 {
                break;
            }
            let plc = &clx[pcd_start..pcd_start + lcb];
            // lcb = 4*(n + 1) + 8*n => 12*n + 4
            if (lcb - 4) % 12 != 0 {
                break;
            }
            let n = (lcb - 4) / 12;
            let mut out = String::new();
            for i in 0..n {
                let cp0 = u32::from_le_bytes(plc[i * 4..i * 4 + 4].try_into().ok()?) as usize;
                let cp1 = u32::from_le_bytes(plc[(i + 1) * 4..(i + 1) * 4 + 4].try_into().ok()?) as usize;
                let char_count = cp1.saturating_sub(cp0);
                let pcd_off = (n + 1) * 4 + i * 8;
                let fc_raw = u32::from_le_bytes(plc[pcd_off + 2..pcd_off + 6].try_into().ok()?);
                let is_ansi = (fc_raw & 0x4000_0000) != 0;
                let fc = (fc_raw & 0x3FFF_FFFF) as usize;
                if is_ansi {
                    let byte_off = fc / 2;
                    let end = (byte_off + char_count).min(wd.len());
                    if byte_off < end {
                        for &b in &wd[byte_off..end] {
                            out.push(cp1252_byte_to_char(b));
                        }
                    }
                } else {
                    let byte_len = char_count.saturating_mul(2);
                    let end = (fc + byte_len).min(wd.len());
                    if fc < end {
                        let units: Vec<u16> = wd[fc..end]
                            .chunks_exact(2)
                            .map(|c| u16::from_le_bytes([c[0], c[1]]))
                            .collect();
                        out.push_str(&String::from_utf16_lossy(&units));
                    }
                }
            }
            if !out.trim().is_empty() {
                return Some(out);
            }
            break;
        } else {
            break;
        }
    }
    None
}

fn extract_word_fallback_text(bytes: &[u8]) -> Option<String> {
    // Scan readable UTF-16LE sequences >= 6 chars first, then ASCII sequences
    let mut best_utf16 = Vec::new();
    let mut cur = Vec::new();
    for pair in bytes.chunks_exact(2) {
        let u = u16::from_le_bytes([pair[0], pair[1]]);
        if (0x0020..=0x024F).contains(&u) || u == 0x000D || u == 0x000A || u == 0x0009 {
            cur.push(u);
        } else {
            if cur.len() >= 8 {
                best_utf16.push(String::from_utf16_lossy(&cur));
            }
            cur.clear();
        }
    }
    if cur.len() >= 8 {
        best_utf16.push(String::from_utf16_lossy(&cur));
    }
    let joined = best_utf16.join("\n");
    if joined.split_whitespace().count() >= 5 {
        return Some(joined);
    }

    let mut ascii_runs = Vec::new();
    let mut s = String::new();
    for &b in bytes {
        if (0x20..=0x7E).contains(&b) || b == b'\r' || b == b'\n' || b == b'\t' {
            s.push(b as char);
        } else {
            if s.trim().len() >= 8 {
                ascii_runs.push(s.trim().to_string());
            }
            s.clear();
        }
    }
    if s.trim().len() >= 8 {
        ascii_runs.push(s.trim().to_string());
    }
    if ascii_runs.is_empty() {
        None
    } else {
        Some(ascii_runs.join("\n"))
    }
}

fn populate_word_legacy_blocks(raw: &str, blocks: &mut Vec<DocumentBlock>) {
    // Strip Word field codes (\x13 ... \x14 visible \x15)
    let mut clean = String::with_capacity(raw.len());
    let mut in_field_instr = false;
    for ch in raw.chars() {
        match ch {
            '\u{0013}' => in_field_instr = true,
            '\u{0014}' => in_field_instr = false,
            '\u{0015}' => in_field_instr = false,
            '\u{0007}' => clean.push('\u{0007}'), // table cell / row mark
            '\r' | '\u{000B}' => clean.push('\n'),
            c if c.is_control() && c != '\n' && c != '\t' => {}
            c if !in_field_instr => clean.push(c),
            _ => {}
        }
    }

    let mut table_rows: Vec<Vec<String>> = Vec::new();
    let mut cur_row: Vec<String> = Vec::new();
    for para in clean.split('\n') {
        if para.contains('\u{0007}') {
            let parts: Vec<&str> = para.split('\u{0007}').collect();
            for (idx, part) in parts.iter().enumerate() {
                let t = part.trim();
                if idx + 1 == parts.len() && t.is_empty() && !cur_row.is_empty() {
                    table_rows.push(std::mem::take(&mut cur_row));
                } else {
                    cur_row.push(t.to_string());
                }
            }
            continue;
        }
        if !table_rows.is_empty() {
            push_block(
                blocks,
                DocumentBlock {
                    kind: "table".into(),
                    text: None,
                    html: None,
                    items: None,
                    rows: Some(std::mem::take(&mut table_rows)),
                },
            );
        }
        let t = para.trim();
        if !t.is_empty() {
            push_block(
                blocks,
                DocumentBlock {
                    kind: "p".into(),
                    text: Some(t.to_string()),
                    html: None,
                    items: None,
                    rows: None,
                },
            );
        }
    }
    if !table_rows.is_empty() {
        push_block(
            blocks,
            DocumentBlock {
                kind: "table".into(),
                text: None,
                html: None,
                items: None,
                rows: Some(table_rows),
            },
        );
    }
}

fn parse_odt_into(bytes: &[u8], doc: &mut ParsedDocument) -> anyhow::Result<()> {
    let mut archive = ZipArchive::new(Cursor::new(bytes))?;
    if let Some(meta_xml) = read_zip_entry_string(&mut archive, "meta.xml") {
        if let Ok(xml) = XmlDoc::parse(&meta_xml) {
            for n in xml.descendants() {
                if n.is_element() && n.tag_name().name() == "title" {
                    if let Some(t) = n.text().map(str::trim).filter(|s| !s.is_empty()) {
                        doc.title = t.to_string();
                    }
                }
            }
        }
    }
    let content = read_zip_entry_string(&mut archive, "content.xml")
        .context("Missing content.xml inside ODT document")?;
    let xml = XmlDoc::parse(&content)?;
    for n in xml.descendants().filter(|n| n.is_element()) {
        match n.tag_name().name() {
            "h" => {
                let txt = collect_node_text(n);
                if !txt.is_empty() {
                    let lvl = n.attribute("outline-level").and_then(|s| s.parse::<u8>().ok()).unwrap_or(1);
                    let kind = match lvl {
                        1 => "h1",
                        2 => "h2",
                        _ => "h3",
                    };
                    push_block(
                        &mut doc.blocks,
                        DocumentBlock {
                            kind: kind.into(),
                            text: Some(txt),
                            html: None,
                            items: None,
                            rows: None,
                        },
                    );
                }
            }
            "p" => {
                // Skip paragraphs nested inside list/table since handled explicitly or directly
                let in_tbl = n.ancestors().any(|a| a.tag_name().name() == "table");
                let in_list = n.ancestors().any(|a| a.tag_name().name() == "list");
                if !in_tbl && !in_list {
                    let txt = collect_node_text(n);
                    if !txt.is_empty() {
                        push_block(
                            &mut doc.blocks,
                            DocumentBlock {
                                kind: "p".into(),
                                text: Some(txt),
                                html: None,
                                items: None,
                                rows: None,
                            },
                        );
                    }
                }
            }
            "list" => {
                let is_root_list = !n.ancestors().any(|a| a.tag_name().name() == "list");
                if is_root_list {
                    let items: Vec<String> = n
                        .descendants()
                        .filter(|c| c.tag_name().name() == "list-item")
                        .map(collect_node_text)
                        .filter(|s| !s.is_empty())
                        .collect();
                    if !items.is_empty() {
                        push_block(
                            &mut doc.blocks,
                            DocumentBlock {
                                kind: "list".into(),
                                text: None,
                                html: None,
                                items: Some(items),
                                rows: None,
                            },
                        );
                    }
                }
            }
            "table" => {
                let mut rows = Vec::new();
                for tr in n.children().filter(|c| c.tag_name().name() == "table-row") {
                    let row: Vec<String> = tr
                        .children()
                        .filter(|c| c.tag_name().name() == "table-cell")
                        .map(collect_node_text)
                        .collect();
                    if !row.is_empty() {
                        rows.push(row);
                    }
                }
                if !rows.is_empty() {
                    push_block(
                        &mut doc.blocks,
                        DocumentBlock {
                            kind: "table".into(),
                            text: None,
                            html: None,
                            items: None,
                            rows: Some(rows),
                        },
                    );
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn collect_node_text(node: Node<'_, '_>) -> String {
    let mut s = String::new();
    for d in node.descendants() {
        if d.is_text() {
            if let Some(t) = d.text() {
                s.push_str(t);
            }
        } else if d.tag_name().name() == "s" {
            s.push(' ');
        } else if d.tag_name().name() == "tab" {
            s.push('\t');
        } else if d.tag_name().name() == "line-break" {
            s.push('\n');
        }
    }
    s.trim().to_string()
}

fn parse_rtf_into(bytes: &[u8], doc: &mut ParsedDocument) {
    let raw = String::from_utf8_lossy(bytes);
    let mut stack: Vec<(usize, bool)> = Vec::new(); // (uc_skip, skip_dest)
    let mut uc = 1usize;
    let mut skip = false;
    let mut out = String::new();
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0usize;

    const SKIP_DESTS: &[&str] = &[
        "fonttbl", "colortbl", "stylesheet", "info", "pict", "object", "fldinst",
        "header", "footer", "headerl", "headerr", "headerf", "footerl", "footerr", "footerf",
        "themedata", "colorschememapping", "latentstyles", "datastore", "xmlopen",
    ];

    while i < chars.len() {
        match chars[i] {
            '{' => {
                stack.push((uc, skip));
                i += 1;
            }
            '}' => {
                if let Some((u, s)) = stack.pop() {
                    uc = u;
                    skip = s;
                }
                i += 1;
            }
            '\\' => {
                i += 1;
                if i >= chars.len() {
                    break;
                }
                let next = chars[i];
                if next == '\'' && i + 2 < chars.len() {
                    let hex: String = chars[i + 1..i + 3].iter().collect();
                    if let Ok(b) = u8::from_str_radix(&hex, 16) {
                        if !skip {
                            out.push(cp1252_byte_to_char(b));
                        }
                    }
                    i += 3;
                } else if matches!(next, '\\' | '{' | '}') {
                    if !skip {
                        out.push(next);
                    }
                    i += 1;
                } else if next == '~' {
                    if !skip {
                        out.push(' ');
                    }
                    i += 1;
                } else if next == '*' {
                    skip = true;
                    i += 1;
                } else if next.is_ascii_alphabetic() {
                    let mut word = String::new();
                    while i < chars.len() && chars[i].is_ascii_alphabetic() {
                        word.push(chars[i]);
                        i += 1;
                    }
                    let mut sign = 1i32;
                    let mut param: Option<i32> = None;
                    if i < chars.len() && (chars[i] == '-' || chars[i].is_ascii_digit()) {
                        if chars[i] == '-' {
                            sign = -1;
                            i += 1;
                        }
                        let mut num = 0i32;
                        let mut has_dig = false;
                        while i < chars.len() && chars[i].is_ascii_digit() {
                            has_dig = true;
                            num = num.saturating_mul(10).saturating_add((chars[i] as u8 - b'0') as i32);
                            i += 1;
                        }
                        if has_dig {
                            param = Some(num * sign);
                        }
                    }
                    if i < chars.len() && chars[i] == ' ' {
                        i += 1;
                    }
                    if SKIP_DESTS.contains(&word.as_str()) {
                        skip = true;
                    } else if word == "uc" {
                        if let Some(v) = param {
                            uc = v.max(0) as usize;
                        }
                    } else if word == "u" {
                        if let Some(v) = param {
                            let code = if v < 0 { (65536 + v) as u32 } else { v as u32 };
                            if !skip {
                                if let Some(ch) = char::from_u32(code) {
                                    out.push(ch);
                                }
                            }
                            let mut rem = uc;
                            while rem > 0 && i < chars.len() && !matches!(chars[i], '{' | '}' | '\\') {
                                i += 1;
                                rem -= 1;
                            }
                        }
                    } else if !skip {
                        match word.as_str() {
                            "par" | "line" => out.push('\n'),
                            "tab" => out.push('\t'),
                            _ => {}
                        }
                    }
                } else {
                    i += 1;
                }
            }
            '\r' | '\n' => i += 1,
            c => {
                if !skip {
                    out.push(c);
                }
                i += 1;
            }
        }
    }

    populate_text_blocks(&out, &mut doc.blocks);
}

fn parse_pptx_into(bytes: &[u8], doc: &mut ParsedDocument) -> anyhow::Result<()> {
    let mut archive = ZipArchive::new(Cursor::new(bytes))?;
    read_core_metadata(&mut archive, doc);

    let mut slide_entries: Vec<(usize, String)> = Vec::new();
    for i in 0..archive.len() {
        if let Ok(f) = archive.by_index(i) {
            let name = f.name().to_string();
            if let Some(rest) = name.strip_prefix("ppt/slides/slide").and_then(|s| s.strip_suffix(".xml")) {
                if let Ok(num) = rest.parse::<usize>() {
                    slide_entries.push((num, name));
                }
            }
        }
    }
    slide_entries.sort_by_key(|a| a.0);

    for (num, path) in &slide_entries {
        if let Some(xml_s) = read_zip_entry_string(&mut archive, path) {
            if let Ok(xml) = XmlDoc::parse(&xml_s) {
                let mut title = String::new();
                let mut body = Vec::new();
                for sp in xml.descendants().filter(|n| n.tag_name().name() == "sp") {
                    let is_title = sp
                        .descendants()
                        .find(|n| n.tag_name().name() == "ph")
                        .and_then(|ph| ph.attribute("type"))
                        .map(|t| t == "title" || t == "ctrTitle")
                        .unwrap_or(false);
                    for p in sp.descendants().filter(|n| n.tag_name().name() == "p") {
                        let line: String = p
                            .descendants()
                            .filter(|n| n.tag_name().name() == "t")
                            .filter_map(|t| t.text())
                            .collect();
                        let t = line.trim();
                        if !t.is_empty() {
                            if is_title && title.is_empty() {
                                title = t.to_string();
                            } else {
                                body.push(t.to_string());
                            }
                        }
                    }
                }
                for tbl in xml.descendants().filter(|n| n.tag_name().name() == "tbl") {
                    for tr in tbl.descendants().filter(|n| n.tag_name().name() == "tr") {
                        let cells: Vec<String> = tr
                            .descendants()
                            .filter(|n| n.tag_name().name() == "tc")
                            .map(|tc| {
                                tc.descendants()
                                    .filter(|n| n.tag_name().name() == "t")
                                    .filter_map(|t| t.text())
                                    .collect::<String>()
                                    .trim()
                                    .to_string()
                            })
                            .collect();
                        let line = cells.join(" | ");
                        if !line.trim().is_empty() {
                            body.push(line);
                        }
                    }
                }

                let notes_path = format!("ppt/notesSlides/notesSlide{num}.xml");
                let notes = read_zip_entry_string(&mut archive, &notes_path).and_then(|nx| {
                    XmlDoc::parse(&nx).ok().map(|nxml| {
                        nxml.descendants()
                            .filter(|n| n.tag_name().name() == "t")
                            .filter_map(|t| t.text())
                            .collect::<Vec<_>>()
                            .join(" ")
                            .trim()
                            .to_string()
                    })
                }).filter(|s| !s.is_empty());

                if title.is_empty() {
                    title = body.first().cloned().unwrap_or_else(|| format!("Slide {num}"));
                }
                doc.slides.push(DocumentSlide {
                    number: *num,
                    title,
                    body,
                    notes,
                });
            }
        }
    }
    doc.page_or_sheet_count = doc.slides.len().max(1);
    Ok(())
}

fn parse_legacy_ppt_into(bytes: &[u8], doc: &mut ParsedDocument) {
    if bytes.starts_with(b"PK\x03\x04") {
        doc.format_label = "PowerPoint Deck (.pptx)".into();
        if parse_pptx_into(bytes, doc).is_ok() {
            return;
        }
    }
    if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]) {
        if let Ok(mut cf) = CompoundFile::open(Cursor::new(bytes)) {
            if let Some(stream) = read_cfb_stream(&mut cf, "/PowerPoint Document")
                .or_else(|| read_cfb_stream(&mut cf, "PowerPoint Document"))
            {
                let mut cur_lines: Vec<String> = Vec::new();
                let mut idx = 0usize;
                let mut slide_num = 1usize;
                while idx + 8 <= stream.len() {
                    let ver_inst = u16::from_le_bytes([stream[idx], stream[idx + 1]]);
                    let rec_type = u16::from_le_bytes([stream[idx + 2], stream[idx + 3]]);
                    let rec_len = u32::from_le_bytes([
                        stream[idx + 4],
                        stream[idx + 5],
                        stream[idx + 6],
                        stream[idx + 7],
                    ]) as usize;
                    idx += 8;
                    let is_container = (ver_inst & 0x000F) == 0x000F;
                    if rec_type == 0x03EE && !cur_lines.is_empty() {
                        // Container Slide boundary
                        let title = cur_lines.remove(0);
                        doc.slides.push(DocumentSlide {
                            number: slide_num,
                            title,
                            body: std::mem::take(&mut cur_lines),
                            notes: None,
                        });
                        slide_num += 1;
                    }
                    if is_container {
                        continue;
                    }
                    let end = (idx + rec_len).min(stream.len());
                    if rec_type == 0x0FA0 {
                        // TextCharsAtom (UTF-16LE)
                        let units: Vec<u16> = stream[idx..end]
                            .chunks_exact(2)
                            .map(|c| u16::from_le_bytes([c[0], c[1]]))
                            .collect();
                        let s = String::from_utf16_lossy(&units).replace('\r', "\n");
                        for line in s.lines() {
                            let t = line.trim();
                            if !t.is_empty() {
                                cur_lines.push(t.to_string());
                            }
                        }
                    } else if rec_type == 0x0FA8 {
                        // TextBytesAtom (ANSI)
                        let s: String = stream[idx..end]
                            .iter()
                            .map(|&b| cp1252_byte_to_char(b))
                            .collect();
                        for line in s.replace('\r', "\n").lines() {
                            let t = line.trim();
                            if !t.is_empty() {
                                cur_lines.push(t.to_string());
                            }
                        }
                    }
                    idx = end;
                }
                if !cur_lines.is_empty() {
                    let title = cur_lines.remove(0);
                    doc.slides.push(DocumentSlide {
                        number: slide_num,
                        title,
                        body: cur_lines,
                        notes: None,
                    });
                }
            }
        }
    }
    if doc.slides.is_empty() {
        let fallback = extract_word_fallback_text(bytes).unwrap_or_default();
        populate_text_blocks(&fallback, &mut doc.blocks);
        doc.warning = Some("Opened binary .ppt using text extraction.".into());
    } else {
        doc.page_or_sheet_count = doc.slides.len();
    }
}

fn parse_odp_into(bytes: &[u8], doc: &mut ParsedDocument) -> anyhow::Result<()> {
    let mut archive = ZipArchive::new(Cursor::new(bytes))?;
    let content = read_zip_entry_string(&mut archive, "content.xml")
        .context("Missing content.xml inside ODP presentation")?;
    let xml = XmlDoc::parse(&content)?;
    for (idx, page) in xml
        .descendants()
        .filter(|n| n.tag_name().name() == "page")
        .enumerate()
    {
        let mut lines: Vec<String> = page
            .descendants()
            .filter(|n| n.tag_name().name() == "p")
            .map(collect_node_text)
            .filter(|s| !s.is_empty())
            .collect();
        let title = if lines.is_empty() {
            format!("Slide {}", idx + 1)
        } else {
            lines.remove(0)
        };
        doc.slides.push(DocumentSlide {
            number: idx + 1,
            title,
            body: lines,
            notes: None,
        });
    }
    doc.page_or_sheet_count = doc.slides.len().max(1);
    Ok(())
}

fn parse_epub_into(bytes: &[u8], doc: &mut ParsedDocument) -> anyhow::Result<()> {
    let mut archive = ZipArchive::new(Cursor::new(bytes))?;
    let container_xml = read_zip_entry_string(&mut archive, "META-INF/container.xml")
        .context("Invalid EPUB: missing container.xml")?;
    let cdoc = XmlDoc::parse(&container_xml)?;
    let opf_path = cdoc
        .descendants()
        .find(|n| n.tag_name().name() == "rootfile")
        .and_then(|n| n.attribute("full-path"))
        .map(str::to_string)
        .context("Invalid EPUB: missing OPF rootfile")?;

    let opf_xml = read_zip_entry_string(&mut archive, &opf_path)
        .context("Invalid EPUB: unreadable OPF manifest")?;
    let opf = XmlDoc::parse(&opf_xml)?;

    for n in opf.descendants().filter(|n| n.is_element()) {
        if n.tag_name().name() == "title" {
            if let Some(t) = n.text().map(str::trim).filter(|s| !s.is_empty()) {
                doc.title = t.to_string();
            }
        } else if n.tag_name().name() == "creator" && doc.author.is_none() {
            if let Some(a) = n.text().map(str::trim).filter(|s| !s.is_empty()) {
                doc.author = Some(a.to_string());
            }
        }
    }

    let opf_dir = opf_path
        .rsplit_once('/')
        .map(|(d, _)| format!("{d}/"))
        .unwrap_or_default();

    let mut id_to_href: HashMap<String, String> = HashMap::new();
    for item in opf.descendants().filter(|n| n.tag_name().name() == "item") {
        if let (Some(id), Some(href)) = (item.attribute("id"), item.attribute("href")) {
            id_to_href.insert(id.to_string(), format!("{opf_dir}{href}"));
        }
    }

    let mut chapter_count = 0usize;
    for iref in opf.descendants().filter(|n| n.tag_name().name() == "itemref") {
        let Some(idref) = iref.attribute("idref") else {
            continue;
        };
        let Some(ch_path) = id_to_href.get(idref) else {
            continue;
        };
        if let Some(xhtml) = read_zip_entry_string(&mut archive, ch_path) {
            chapter_count += 1;
            let stripped = strip_html_tags(&xhtml);
            if !stripped.trim().is_empty() {
                if chapter_count > 1 {
                    push_block(
                        &mut doc.blocks,
                        DocumentBlock {
                            kind: "page_break".into(),
                            text: Some(format!("Chapter {chapter_count}")),
                            html: None,
                            items: None,
                            rows: None,
                        },
                    );
                }
                populate_text_blocks(&stripped, &mut doc.blocks);
            }
        }
    }
    doc.page_or_sheet_count = chapter_count.max(1);
    Ok(())
}

/// Lightweight PDF metadata & text stream extractor paired with Chromium PDFium visual view on Windows.
fn parse_pdf_into(bytes: &[u8], doc: &mut ParsedDocument) {
    let raw = String::from_utf8_lossy(bytes);
    // Extract /Title (...) and /Author (...)
    if let Some(title) = extract_pdf_info_field(&raw, "/Title") {
        doc.title = title;
    }
    if let Some(author) = extract_pdf_info_field(&raw, "/Author") {
        doc.author = Some(author);
    }

    let mut page_count = raw.matches("/Type /Page").count();
    let compact_pages = raw.matches("/Type/Page").count();
    page_count = page_count.max(compact_pages).max(1);
    // Do not count /Type /Pages
    let pages_nodes = raw.matches("/Type /Pages").count() + raw.matches("/Type/Pages").count();
    doc.page_or_sheet_count = page_count.saturating_sub(pages_nodes).max(1);

    let mut all_text = String::new();
    let mut scan_pos = 0usize;
    while let Some(s_rel) = find_bytes(&bytes[scan_pos..], b"stream") {
        let stream_kw = scan_pos + s_rel + 6;
        let Some(e_rel) = find_bytes(&bytes[stream_kw..], b"endstream") else {
            break;
        };
        let mut data_start = stream_kw;
        if bytes.get(data_start) == Some(&b'\r') {
            data_start += 1;
        }
        if bytes.get(data_start) == Some(&b'\n') {
            data_start += 1;
        }
        let mut data_end = stream_kw + e_rel;
        while data_end > data_start && matches!(bytes[data_end - 1], b'\r' | b'\n') {
            data_end -= 1;
        }
        if data_end > data_start {
            let chunk = &bytes[data_start..data_end];
            let mut decoded = Vec::new();
            let mut dec = ZlibDecoder::new(chunk);
            let content = if dec.by_ref().take(MAX_ZIP_ENTRY_BYTES as u64).read_to_end(&mut decoded).is_ok()
                && !decoded.is_empty()
            {
                String::from_utf8_lossy(&decoded).into_owned()
            } else {
                String::from_utf8_lossy(chunk).into_owned()
            };
            extract_pdf_text_operators(&content, &mut all_text);
        }
        scan_pos = stream_kw + e_rel + 9;
        if all_text.len() > MAX_RAW_TEXT_CHARS {
            break;
        }
    }

    let trimmed = all_text.trim();
    if trimmed.is_empty() {
        doc.warning = Some(
            "This PDF contains scanned images or custom font encodings. Open Visual PDF View for full page rendering."
                .into(),
        );
    } else {
        populate_text_blocks(trimmed, &mut doc.blocks);
        doc.raw_text = clamp_raw_text(trimmed);
    }
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn extract_pdf_info_field(raw: &str, key: &str) -> Option<String> {
    let idx = raw.find(key)?;
    let rest = raw[idx + key.len()..].trim_start();
    if !rest.starts_with('(') {
        return None;
    }
    let mut depth = 0i32;
    let mut out = String::new();
    let mut esc = false;
    for ch in rest.chars() {
        if esc {
            out.push(ch);
            esc = false;
            continue;
        }
        if ch == '\\' {
            esc = true;
            continue;
        }
        if ch == '(' {
            depth += 1;
            if depth > 1 {
                out.push(ch);
            }
        } else if ch == ')' {
            depth -= 1;
            if depth <= 0 {
                break;
            }
            out.push(ch);
        } else {
            out.push(ch);
        }
    }
    let t = out.trim();
    if t.is_empty() {
        None
    } else {
        Some(t.to_string())
    }
}

fn extract_pdf_text_operators(stream: &str, out: &mut String) {
    let mut in_bt = false;
    let chars: Vec<char> = stream.chars().collect();
    let mut i = 0usize;
    let mut line_has_text = false;

    while i < chars.len() {
        if chars[i] == '(' && in_bt {
            let mut s = String::new();
            let mut depth = 1i32;
            i += 1;
            while i < chars.len() && depth > 0 {
                let c = chars[i];
                if c == '\\' && i + 1 < chars.len() {
                    i += 1;
                    match chars[i] {
                        'n' => s.push('\n'),
                        'r' => s.push('\r'),
                        't' => s.push('\t'),
                        other => s.push(other),
                    }
                } else if c == '(' {
                    depth += 1;
                    s.push('(');
                } else if c == ')' {
                    depth -= 1;
                    if depth > 0 {
                        s.push(')');
                    }
                } else if !c.is_control() || c == ' ' {
                    s.push(c);
                }
                i += 1;
            }
            if !s.is_empty() {
                out.push_str(&s);
                line_has_text = true;
            }
            continue;
        }
        if chars[i].is_ascii_alphabetic() {
            let mut tok = String::new();
            while i < chars.len() && chars[i].is_ascii_alphabetic() {
                tok.push(chars[i]);
                i += 1;
            }
            match tok.as_str() {
                "BT" => in_bt = true,
                "ET" => {
                    if line_has_text {
                        out.push('\n');
                        line_has_text = false;
                    }
                    in_bt = false;
                }
                "T" | "Td" | "TD" | "Tm" => {
                    if in_bt && line_has_text && !out.ends_with('\n') && !out.ends_with(' ') {
                        out.push(' ');
                    }
                }
                _ => {}
            }
            continue;
        }
        i += 1;
    }
}

fn parse_fallback_or_sniff(bytes: &[u8], ext: &str, doc: &mut ParsedDocument) {
    // Check magic bytes even if extension is unusual/missing
    if bytes.starts_with(b"%PDF-") {
        doc.category = DocumentCategory::Pdf;
        doc.format_label = "PDF Document".into();
        parse_pdf_into(bytes, doc);
        return;
    }
    let trim_start = bytes
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .unwrap_or(0);
    if bytes[trim_start..].starts_with(b"{\\rtf") {
        doc.category = DocumentCategory::Word;
        doc.format_label = "Rich Text Format".into();
        parse_rtf_into(bytes, doc);
        return;
    }
    if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]) {
        doc.category = DocumentCategory::Word;
        doc.format_label = "OLE2 Document".into();
        parse_legacy_doc_into(bytes, doc);
        return;
    }

    let is_code_or_data = matches!(
        ext,
        "json"
            | "jsonl"
            | "xml"
            | "yaml"
            | "yml"
            | "toml"
            | "ini"
            | "conf"
            | "env"
            | "sql"
            | "rs"
            | "ts"
            | "tsx"
            | "js"
            | "jsx"
            | "py"
            | "java"
            | "kt"
            | "go"
            | "c"
            | "cpp"
            | "h"
            | "hpp"
            | "cs"
            | "css"
            | "scss"
            | "sh"
            | "ps1"
            | "bat"
            | "html"
            | "htm"
    );

    let binary_bytes = bytes
        .iter()
        .take(4096)
        .filter(|&&b| b == 0 || (b < 0x09 && b != b'\t'))
        .count();

    if binary_bytes > 24 && !bytes.starts_with(&[0xFF, 0xFE]) && !bytes.starts_with(&[0xFE, 0xFF]) {
        doc.category = DocumentCategory::Unknown;
        doc.format_label = format!(
            "{} File",
            if ext.is_empty() {
                "Binary".into()
            } else {
                ext.to_ascii_uppercase()
            }
        );
        let extracted = extract_word_fallback_text(bytes).unwrap_or_default();
        if extracted.is_empty() {
            doc.warning = Some("Binary file detected — no embedded readable text strings found.".into());
        } else {
            doc.warning = Some("Binary format inspected via embedded readable text extraction.".into());
            doc.raw_text = clamp_raw_text(&extracted);
        }
        return;
    }

    let mut text = decode_text_smart(bytes);
    let trimmed_text = text.trim_start();
    if ext == "json" || (ext.is_empty() && (trimmed_text.starts_with('{') || trimmed_text.starts_with('['))) {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&text) {
            if let Ok(pretty) = serde_json::to_string_pretty(&val) {
                text = pretty;
            }
            doc.category = DocumentCategory::CodeOrData;
            doc.format_label = "JSON Data".into();
            doc.raw_text = clamp_raw_text(&text);
            return;
        }
    }

    if is_code_or_data {
        doc.category = DocumentCategory::CodeOrData;
        doc.format_label = format!("{} Source", ext.to_ascii_uppercase());
    } else {
        doc.category = DocumentCategory::Text;
        doc.format_label = match ext {
            "log" => "Log File".into(),
            "srt" | "vtt" => "Subtitle Transcript".into(),
            _ => "Text Document".into(),
        };
        populate_text_blocks(&text, &mut doc.blocks);
    }
    doc.raw_text = clamp_raw_text(&text);
}

fn populate_text_blocks(text: &str, blocks: &mut Vec<DocumentBlock>) {
    for line in text.replace("\r\n", "\n").split('\n') {
        let t = line.trim();
        if !t.is_empty() {
            push_block(
                blocks,
                DocumentBlock {
                    kind: "p".into(),
                    text: Some(t.to_string()),
                    html: None,
                    items: None,
                    rows: None,
                },
            );
        }
    }
}

fn strip_html_tags(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    let mut skip_block = false;
    let low = html.to_ascii_lowercase();
    let bytes = html.as_bytes();
    let low_bytes = low.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        if !in_tag && bytes[i] == b'<' {
            in_tag = true;
            if low_bytes[i..].starts_with(b"<script") || low_bytes[i..].starts_with(b"<style") {
                skip_block = true;
            } else if low_bytes[i..].starts_with(b"</script") || low_bytes[i..].starts_with(b"</style") {
                skip_block = false;
            } else if low_bytes[i..].starts_with(b"<p")
                || low_bytes[i..].starts_with(b"<br")
                || low_bytes[i..].starts_with(b"<div")
                || low_bytes[i..].starts_with(b"<h")
                || low_bytes[i..].starts_with(b"<li")
            {
                if !out.ends_with('\n') {
                    out.push('\n');
                }
            }
            i += 1;
            continue;
        }
        if in_tag {
            if bytes[i] == b'>' {
                in_tag = false;
            }
            i += 1;
            continue;
        }
        if !skip_block {
            // Decode UTF-8 char safely
            let rest = &html[i..];
            if let Some(ch) = rest.chars().next() {
                out.push(ch);
                i += ch.len_utf8();
                continue;
            }
        }
        i += 1;
    }
    html_escape::decode_html_entities(&out).into_owned()
}
