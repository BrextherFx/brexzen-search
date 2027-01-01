//! Universal local document opening, PDF text extraction for Reader/AI, and drag-and-drop staging.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use brex_core::documents::{
    build_document_route, extract_document_path_from_route, is_document_viewer_extension,
    is_native_browser_file_extension, parse_document, target_url_for_local_file,
};
use brex_core::security::PromptInjectionDetector;
use serde_json::json;
use uuid::Uuid;

use super::*;

const MAX_UPLOAD_BYTES: usize = 48 * 1024 * 1024;

impl AppState {
    /// Opens a local file inside a Brexzen tab, routing PDFs/HTML/media to Chromium (`file:///`)
    /// and all Office/Word/Excel/PowerPoint/EPUB/Markdown/Code/Text docs to `search://doc?path=...`.
    pub fn open_local_path(self: &Arc<Self>, path: &Path, in_new_tab: bool) -> Uuid {
        let target_url = target_url_for_local_file(path).unwrap_or_else(|| build_document_route(path));
        let tab_id = self.open_or_navigate_tab(&target_url, in_new_tab, false, false, None);
        if target_url.to_ascii_lowercase().starts_with("file://")
            && path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("pdf"))
                .unwrap_or(false)
        {
            self.sync_pdf_ai_context_async(tab_id, target_url, path.to_path_buf());
        }
        tab_id
    }

    /// Shows the native file picker asynchronously with filters for PDFs, Office suites, ebooks, web, and code files.
    pub fn pick_and_open_document(self: &Arc<Self>) {
        let this = Arc::clone(self);
        tokio::spawn(async move {
            if let Some(handle) = rfd::AsyncFileDialog::new()
                .set_title("Open Document or File in Brexzen")
                .add_filter(
                    "All Supported Documents",
                    &[
                        "pdf", "doc", "docx", "docm", "odt", "rtf", "xls", "xlsx", "xlsm", "xlsb",
                        "ods", "csv", "tsv", "ppt", "pptx", "pptm", "odp", "epub", "md", "markdown",
                        "txt", "log", "json", "xml", "yaml", "yml", "html", "htm", "svg", "png",
                        "jpg", "jpeg", "webp", "rs", "py", "ts", "tsx", "js", "jsx", "kt", "java",
                    ],
                )
                .add_filter("PDF & eBooks", &["pdf", "epub"])
                .add_filter("Word & Text Documents", &["doc", "docx", "docm", "odt", "rtf", "txt", "md", "markdown"])
                .add_filter("Excel & Spreadsheets", &["xls", "xlsx", "xlsm", "xlsb", "ods", "csv", "tsv"])
                .add_filter("PowerPoint & Presentations", &["ppt", "pptx", "pptm", "odp"])
                .add_filter("Web, Code & Data", &["html", "htm", "svg", "json", "xml", "yaml", "yml", "toml", "sql", "csv", "log"])
                .add_filter("All Files", &["*"])
                .pick_file()
                .await
            {
                this.open_local_path(handle.path(), true);
            }
        });
    }

    /// Parses a document on a blocking worker thread and pushes `document_loaded` / `document_error`
    /// to the Chrome UI while syncing plain text into the AI Sidecar snapshot cache.
    pub fn load_and_push_document(self: &Arc<Self>, path_str: &str, tab_id: Option<Uuid>) {
        let trimmed = path_str.trim().to_string();
        if trimmed.is_empty() {
            self.emit(HostCommand::PushChromeJson(json!({
                "type": "document_error",
                "path": "",
                "error": "No document path provided."
            })));
            return;
        }
        let this = Arc::clone(self);
        tokio::spawn(async move {
            let path_clone = trimmed.clone();
            let parsed = tokio::task::spawn_blocking(move || parse_document(Path::new(&path_clone))).await;
            match parsed {
                Ok(Ok(doc)) => {
                    let target_tid = tab_id.or_else(|| this.inner.read().unwrap().active_tab_id);
                    if let Some(tid) = target_tid {
                        let excerpt: String = doc.raw_text.chars().take(36_000).collect();
                        let route = build_document_route(Path::new(&doc.path));
                        let warn = PromptInjectionDetector::contains_injection_attempt(&excerpt);
                        let mut g = this.inner.write().unwrap();
                        if let Some(t) = g.snapshot.tabs.iter_mut().find(|t| t.id == tid) {
                            t.title = doc.file_name.clone();
                            t.is_loading = false;
                            t.load_error = None;
                        }
                        g.last_page_snapshots.insert(
                            tid,
                            (route.clone(), doc.title.clone(), excerpt.clone()),
                        );
                        if g.active_tab_id == Some(tid) {
                            g.ai_page_context_url = route;
                            g.ai_page_context_title = doc.title.clone();
                            g.ai_page_text = excerpt;
                            g.ai_page_injection_warning = warn;
                        }
                    }
                    if !doc.sheets.is_empty() {
                        this.cache_doc_sheets(&trimmed, doc.sheets.clone());
                    }
                    this.emit(HostCommand::SyncChromeUi);
                    this.emit(HostCommand::PushChromeJson(json!({
                        "type": "document_loaded",
                        "path": trimmed,
                        "tabId": target_tid.map(|u| u.to_string()),
                        "document": doc,
                        "excelFunctions": if !doc.sheets.is_empty() {
                            Some(brex_core::excel_eval::function_catalog())
                        } else {
                            None
                        },
                    })));
                }
                Ok(Err(err)) => {
                    this.emit(HostCommand::PushChromeJson(json!({
                        "type": "document_error",
                        "path": trimmed,
                        "error": err.to_string(),
                    })));
                }
                Err(join_err) => {
                    this.emit(HostCommand::PushChromeJson(json!({
                        "type": "document_error",
                        "path": trimmed,
                        "error": format!("Document worker failed: {join_err}"),
                    })));
                }
            }
        });
    }

    fn cache_doc_sheets(&self, key: &str, sheets: Vec<brex_core::documents::DocumentSheet>) {
        if sheets.is_empty() {
            return;
        }
        let mut cache = self.doc_sheets_cache.lock().unwrap();
        if cache.len() >= 16 && !cache.contains_key(key) {
            if let Some(oldest) = cache.keys().next().cloned() {
                cache.remove(&oldest);
            }
        }
        cache.insert(key.to_string(), sheets);
    }

    fn emit_excel_eval_result(
        &self,
        path: &str,
        sheet_idx: usize,
        row: usize,
        col: usize,
        formula: &str,
        req_id: Option<&str>,
        eval_res: Result<String, String>,
    ) {
        match eval_res {
            Ok(value) => {
                self.emit(HostCommand::PushChromeJson(json!({
                    "type": "excel_eval_result",
                    "path": path,
                    "sheetIndex": sheet_idx,
                    "row": row,
                    "col": col,
                    "formula": formula,
                    "reqId": req_id,
                    "ok": true,
                    "value": value,
                })));
            }
            Err(err) => {
                self.emit(HostCommand::PushChromeJson(json!({
                    "type": "excel_eval_result",
                    "path": path,
                    "sheetIndex": sheet_idx,
                    "row": row,
                    "col": col,
                    "formula": formula,
                    "reqId": req_id,
                    "ok": false,
                    "error": err,
                })));
            }
        }
    }

    /// Evaluates a user-entered Excel formula against the cached sheets of an open workbook
    /// (parsing asynchronously off the UI thread if not yet cached) and pushes `excel_eval_result`.
    pub fn eval_excel_formula(
        self: &Arc<Self>,
        path_str: &str,
        sheet_idx: usize,
        row: usize,
        col: usize,
        formula: &str,
        req_id: Option<&str>,
    ) {
        let trimmed = path_str.trim().to_string();
        let cached = self.doc_sheets_cache.lock().unwrap().get(&trimmed).cloned();
        if let Some(sheets) = cached {
            let eval_res =
                brex_core::excel_eval::evaluate_formula(formula, &sheets, sheet_idx, row, col);
            self.emit_excel_eval_result(&trimmed, sheet_idx, row, col, formula, req_id, eval_res);
            return;
        }
        let this = Arc::clone(self);
        let formula_owned = formula.to_string();
        let req_owned = req_id.map(str::to_string);
        tokio::spawn(async move {
            let path_for_parse = trimmed.clone();
            let parsed =
                tokio::task::spawn_blocking(move || parse_document(Path::new(&path_for_parse)))
                    .await;
            match parsed {
                Ok(Ok(doc)) => {
                    this.cache_doc_sheets(&trimmed, doc.sheets.clone());
                    let eval_res = brex_core::excel_eval::evaluate_formula(
                        &formula_owned,
                        &doc.sheets,
                        sheet_idx,
                        row,
                        col,
                    );
                    this.emit_excel_eval_result(
                        &trimmed,
                        sheet_idx,
                        row,
                        col,
                        &formula_owned,
                        req_owned.as_deref(),
                        eval_res,
                    );
                }
                Ok(Err(e)) => {
                    this.emit_excel_eval_result(
                        &trimmed,
                        sheet_idx,
                        row,
                        col,
                        &formula_owned,
                        req_owned.as_deref(),
                        Err(e.to_string()),
                    );
                }
                Err(e) => {
                    this.emit_excel_eval_result(
                        &trimmed,
                        sheet_idx,
                        row,
                        col,
                        &formula_owned,
                        req_owned.as_deref(),
                        Err(format!("Document worker failed: {e}")),
                    );
                }
            }
        });
    }

    /// Saves a drag-and-dropped / file-input document into `%LOCALAPPDATA%\BrexSearch\TempDocs`
    /// (for Chromium environments where `File.path` isn't exposed to JS) and opens it.
    pub fn save_and_open_dropped_document(
        self: &Arc<Self>,
        raw_name: &str,
        base64_data: &str,
        in_new_tab: bool,
    ) {
        let Some(bytes) = decode_base64_capped(base64_data, MAX_UPLOAD_BYTES) else {
            self.inner.write().unwrap().transient_toast =
                Some("Document exceeds the 48 MB limit or could not be decoded.".to_string());
            self.emit(HostCommand::SyncChromeUi);
            return;
        };

        let safe_name = sanitize_file_name(raw_name);
        let dir = self.temp_docs_dir();
        let _ = std::fs::create_dir_all(&dir);
        cleanup_old_temp_docs(&dir);

        let dest = unique_temp_doc_path(&dir, &safe_name);
        if let Err(e) = std::fs::write(&dest, bytes) {
            self.inner.write().unwrap().transient_toast =
                Some(format!("Could not stage document: {e}"));
            self.emit(HostCommand::SyncChromeUi);
            return;
        }
        self.open_local_path(&dest, in_new_tab);
    }

    /// If a downloaded item is a document or native browser file, opens it right inside Brexzen.
    pub fn can_open_in_browser(path: &Path) -> bool {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        is_document_viewer_extension(&ext) || is_native_browser_file_extension(&ext)
    }

    /// Maps `file:///` non-browser docs to `search://doc?path=...`, leaving PDFs/HTML/images on `file:///`.
    pub(super) fn rewrite_file_url_if_doc(url: &str) -> Option<String> {
        if !url.trim().to_ascii_lowercase().starts_with("file://") {
            return None;
        }
        let parsed = url::Url::parse(url.trim()).ok()?;
        let path = parsed.to_file_path().ok()?;
        target_url_for_local_file(&path)
    }

    /// Extracts PDF text cleanly in the background so AI Summarize & Ask AI work on visual `file:///...pdf` tabs.
    pub fn sync_pdf_ai_context_if_needed(self: &Arc<Self>, tab_id: Uuid, url: &str) {
        let low = url.trim().to_ascii_lowercase();
        if !low.starts_with("file://") {
            return;
        }
        let Ok(parsed) = url::Url::parse(url.trim()) else {
            return;
        };
        let Ok(path) = parsed.to_file_path() else {
            return;
        };
        if !path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("pdf"))
            .unwrap_or(false)
        {
            return;
        }
        let already_cached = self
            .inner
            .read()
            .unwrap()
            .last_page_snapshots
            .get(&tab_id)
            .map(|(u, _, t)| u == url && !t.trim().is_empty())
            .unwrap_or(false);
        if !already_cached {
            self.sync_pdf_ai_context_async(tab_id, url.to_string(), path);
        }
    }

    fn sync_pdf_ai_context_async(self: &Arc<Self>, tab_id: Uuid, url: String, path: PathBuf) {
        let this = Arc::clone(self);
        tokio::spawn(async move {
            let Ok(Ok(doc)) = tokio::task::spawn_blocking(move || parse_document(&path)).await else {
                return;
            };
            let excerpt: String = doc.raw_text.chars().take(36_000).collect();
            if excerpt.trim().is_empty() {
                return;
            }
            let warn = PromptInjectionDetector::contains_injection_attempt(&excerpt);
            let mut g = this.inner.write().unwrap();
            let title = if !doc.title.trim().is_empty() {
                doc.title.clone()
            } else {
                doc.file_name.clone()
            };
            g.last_page_snapshots
                .insert(tab_id, (url.clone(), title.clone(), excerpt.clone()));
            if g.active_tab_id == Some(tab_id) {
                g.ai_page_context_url = url;
                g.ai_page_context_title = title;
                g.ai_page_text = excerpt;
                g.ai_page_injection_warning = warn;
            }
            drop(g);
            this.emit(HostCommand::SyncChromeUi);
        });
    }

    /// Toggles Reader Mode cleanly between visual `file:///...pdf` and extracted `search://doc?path=...pdf`.
    /// Returns `Some(next_url)` when toggling a PDF tab; returns `None` for normal HTTP/HTML pages.
    pub(super) fn try_toggle_pdf_reader_url(url: &str) -> Option<String> {
        let low = url.trim().to_ascii_lowercase();
        if low.starts_with("search://doc?") || low.starts_with("search://documents") {
            if let Some(p) = extract_document_path_from_route(url) {
                let path = Path::new(&p);
                if path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("pdf"))
                    .unwrap_or(false)
                {
                    return url::Url::from_file_path(path).ok().map(|u| u.to_string());
                }
            }
            return None;
        }
        if low.starts_with("file://") {
            if let Ok(parsed) = url::Url::parse(url.trim()) {
                if let Ok(path) = parsed.to_file_path() {
                    if path
                        .extension()
                        .and_then(|e| e.to_str())
                        .map(|e| e.eq_ignore_ascii_case("pdf"))
                        .unwrap_or(false)
                    {
                        return Some(build_document_route(&path));
                    }
                }
            }
        }
        None
    }

    fn temp_docs_dir(&self) -> PathBuf {
        self.data_manager
            .vault_path()
            .parent()
            .map(|p| p.join("TempDocs"))
            .unwrap_or_else(std::env::temp_dir)
    }
}

pub(super) fn sanitize_file_name(name: &str) -> String {
    let base = Path::new(name)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("document.txt")
        .trim();
    let cleaned: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.trim().is_empty() || cleaned == "." || cleaned == ".." {
        "document.txt".to_string()
    } else {
        cleaned.chars().take(120).collect()
    }
}

pub(super) fn unique_temp_doc_path(dir: &Path, safe_name: &str) -> PathBuf {
    let candidate = dir.join(safe_name);
    if !candidate.exists() {
        return candidate;
    }
    let stem = Path::new(safe_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("document");
    let ext = Path::new(safe_name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");
    let tag = &Uuid::new_v4().simple().to_string()[..6];
    let with_tag = if ext.is_empty() {
        format!("{stem}_{tag}")
    } else {
        format!("{stem}_{tag}.{ext}")
    };
    dir.join(with_tag)
}

fn cleanup_old_temp_docs(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let cutoff = std::time::SystemTime::now()
        .checked_sub(std::time::Duration::from_secs(7 * 24 * 3600));
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else { continue };
        if let (Some(limit), Ok(modified)) = (cutoff, meta.modified()) {
            if modified < limit {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

fn decode_base64_capped(input: &str, max_bytes: usize) -> Option<Vec<u8>> {
    let cleaned: Vec<u8> = input
        .as_bytes()
        .iter()
        .copied()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if cleaned.len() % 4 != 0 {
        return None;
    }
    let approx = (cleaned.len() / 4) * 3;
    if approx > max_bytes + 4 {
        return None;
    }
    let mut out = Vec::with_capacity(approx);
    for chunk in cleaned.chunks_exact(4) {
        let a = b64_val(chunk[0])?;
        let b = b64_val(chunk[1])?;
        out.push((a << 2) | (b >> 4));
        if chunk[2] != b'=' {
            let c = b64_val(chunk[2])?;
            out.push((b << 4) | (c >> 2));
            if chunk[3] != b'=' {
                let d = b64_val(chunk[3])?;
                out.push((c << 6) | d);
            }
        } else if chunk[3] != b'=' {
            return None;
        }
        if out.len() > max_bytes {
            return None;
        }
    }
    Some(out)
}

#[inline]
fn b64_val(b: u8) -> Option<u8> {
    match b {
        b'A'..=b'Z' => Some(b - b'A'),
        b'a'..=b'z' => Some(b - b'a' + 26),
        b'0'..=b'9' => Some(b - b'0' + 52),
        b'+' | b'-' => Some(62),
        b'/' | b'_' => Some(63),
        _ => None,
    }
}
