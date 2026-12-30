use std::io::Cursor;
use std::path::Path;
use std::sync::OnceLock;
use anyhow::bail;
use regex::Regex;
use url::Url;
use uuid::Uuid;

use crate::models::{BookmarkNode, CredentialRecord, FeedItem, PinFolder, Space, TabItem};

/// Parses Chrome Web Store CRX3 packages ("Cr24", version 3) and safely extracts ZIP entries.
pub struct Crx3Reader;

impl Crx3Reader {
    pub fn extract_extension_id(input: &str) -> Option<String> {
        static PURE_ID: OnceLock<Regex> = OnceLock::new();
        static STORE_ID: OnceLock<Regex> = OnceLock::new();

        let trimmed = input.trim();
        let pure_re = PURE_ID.get_or_init(|| Regex::new(r"^[a-p]{32}$").unwrap());
        if pure_re.is_match(trimmed) {
            return Some(trimmed.to_string());
        }
        if let Ok(uri) = Url::parse(trimmed) {
            let host = uri.host_str().unwrap_or("");
            if host.eq_ignore_ascii_case("chromewebstore.google.com")
                || host.eq_ignore_ascii_case("chrome.google.com")
            {
                let store_re = STORE_ID.get_or_init(|| {
                    Regex::new(r"(?:^/detail/(?:[^/]+/)?|^/webstore/detail/(?:[^/]+/)?)([a-p]{32})(?:/.*)?$").unwrap()
                });
                if let Some(caps) = store_re.captures(uri.path()) {
                    return caps.get(1).map(|m| m.as_str().to_string());
                }
            }
        }
        None
    }

    pub fn extract_zip_payload(crx_bytes: &[u8]) -> anyhow::Result<Vec<u8>> {
        if crx_bytes.len() < 12 || &crx_bytes[0..4] != b"Cr24" {
            bail!("Not a valid CRX3 archive.");
        }
        let version = u32::from_le_bytes(crx_bytes[4..8].try_into()?);
        if version != 3 {
            bail!("Unsupported CRX version {version}; expected CRX3.");
        }
        let proto_header_size = u32::from_le_bytes(crx_bytes[8..12].try_into()?) as usize;
        if proto_header_size > 16 * 1024 * 1024 {
            bail!("CRX3 header size exceeds safety cap.");
        }
        let start = 12 + proto_header_size;
        if start > crx_bytes.len() {
            bail!("Truncated CRX3 archive.");
        }
        Ok(crx_bytes[start..].to_vec())
    }

    pub fn extract_safely(zip_bytes: &[u8], dest_dir: &Path) -> anyhow::Result<()> {
        std::fs::create_dir_all(dest_dir)?;
        let canonical_root = std::fs::canonicalize(dest_dir)?;
        let mut archive = zip::ZipArchive::new(Cursor::new(zip_bytes))?;
        for i in 0..archive.len() {
            let mut file = archive.by_index(i)?;
            if file.is_dir() {
                continue;
            }
            let Some(enclosed) = file.enclosed_name() else {
                bail!("Zip entry escapes target directory: {}", file.name());
            };
            let target_path = canonical_root.join(enclosed);
            if let Some(parent) = target_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut out = std::fs::File::create(&target_path)?;
            std::io::copy(&mut file, &mut out)?;
        }
        Ok(())
    }
}

/// Safe HTML-escaping GFM Markdown renderer matching Search's Reader Mode & Markdown.swift.
pub struct MarkdownRenderer;

impl MarkdownRenderer {
    pub fn render_document(
        markdown: &str,
        title: &str,
        source_url: &str,
        look_override: Option<&str>,
    ) -> String {
        let safe_title = html_escape::encode_text(title);
        let host = Url::parse(source_url)
            .ok()
            .and_then(|u| u.host_str().map(str::to_string))
            .unwrap_or_else(|| source_url.to_string());
        let safe_host = html_escape::encode_text(&host);
        let body_html = Self::render_body(markdown);
        let look_attr = match look_override {
            Some("light") => " data-office-look=\"light\"",
            Some("dark") => " data-office-look=\"dark\"",
            _ => "",
        };

        format!(
            r#"<!doctype html>
<html{look_attr}>
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>{safe_title}</title>
<style>
:root{{color-scheme:light;--r-ground:#fff;--r-ink:#171717;--r-quiet:#a3a3a3;--r-aside:#555;--r-rule:#e8e8e8;--r-code:#f5f5f5;--r-picture:none}}
@media (prefers-color-scheme:dark){{:root:not([data-office-look=light]){{color-scheme:dark;--r-ground:#1c1c1c;--r-ink:#e0e0e0;--r-quiet:#8a8a8a;--r-aside:#a8a8a8;--r-rule:#333;--r-code:#2a2a2a;--r-picture:brightness(.92)}}}}
:root[data-office-look=dark]{{color-scheme:dark;--r-ground:#1c1c1c;--r-ink:#e0e0e0;--r-quiet:#8a8a8a;--r-aside:#a8a8a8;--r-rule:#333;--r-code:#2a2a2a;--r-picture:brightness(.92)}}
html,body{{background:var(--r-ground)!important;margin:0!important;padding:0!important}}
#office-reader{{max-width:38em;margin:0 auto;padding:72px 24px 160px;font:400 18px/1.72 Georgia,"Times New Roman",serif;color:var(--r-ink)}}
#office-reader h1{{font:600 30px/1.24 "Segoe UI",system-ui,sans-serif;margin:0 0 8px;letter-spacing:-0.01em}}
#office-reader .office-from{{font:400 12px/1 "Segoe UI",system-ui,sans-serif;color:var(--r-quiet);margin:0 0 40px;text-transform:uppercase;letter-spacing:.06em}}
#office-reader p{{margin:0 0 1.35em}}
#office-reader img{{max-width:100%;height:auto;border-radius:6px;margin:1.6em 0;display:block;filter:var(--r-picture)}}
#office-reader a{{color:var(--r-ink);text-underline-offset:3px}}
#office-reader h2,#office-reader h3{{font:600 20px/1.3 "Segoe UI",system-ui,sans-serif;margin:2em 0 .6em}}
#office-reader h4,#office-reader h5,#office-reader h6{{font:600 16px/1.4 "Segoe UI",system-ui,sans-serif;margin:1.8em 0 .5em}}
#office-reader pre,#office-reader code{{font-family:Consolas,"Cascadia Code",monospace;font-size:14px}}
#office-reader pre{{background:var(--r-code);padding:14px;border-radius:8px;overflow:auto}}
#office-reader :not(pre)>code{{background:var(--r-code);padding:.1em .35em;border-radius:4px}}
#office-reader blockquote{{margin:1.6em 0;padding-left:1.2em;border-left:2px solid var(--r-rule);color:var(--r-aside)}}
#office-reader ul,#office-reader ol{{margin:0 0 1.35em;padding-left:1.4em}}
#office-reader li{{margin:.3em 0}}
#office-reader hr{{border:0;border-top:1px solid var(--r-rule);margin:2.4em 0}}
#office-reader .office-wide{{overflow-x:auto;margin:1.6em 0}}
#office-reader table{{border-collapse:collapse;font:400 15px/1.5 "Segoe UI",system-ui,sans-serif;width:100%}}
#office-reader th,#office-reader td{{border-bottom:1px solid var(--r-rule);padding:8px 12px 8px 0;text-align:left;vertical-align:top}}
#office-reader th{{font-weight:600}}
</style>
</head>
<body>
<article id="office-reader">
  <div class="office-from">{safe_host}</div>
  {body_html}
</article>
</body>
</html>"#
        )
    }

    pub fn render_body(markdown: &str) -> String {
        static HEADING_RE: OnceLock<Regex> = OnceLock::new();
        static RULE_RE: OnceLock<Regex> = OnceLock::new();
        static UL_RE: OnceLock<Regex> = OnceLock::new();
        static OL_RE: OnceLock<Regex> = OnceLock::new();
        static TABLE_SEP_RE: OnceLock<Regex> = OnceLock::new();

        let heading_re = HEADING_RE.get_or_init(|| Regex::new(r"^(#{1,6})\s+(.+)$").unwrap());
        let rule_re = RULE_RE.get_or_init(|| {
            Regex::new(r"^(?:(?:\s*-){3,}|(?:\s*\*){3,}|(?:\s*_){3,})\s*$").unwrap()
        });
        let ul_re = UL_RE.get_or_init(|| Regex::new(r"^[-*+]\s+(.+)$").unwrap());
        let ol_re = OL_RE.get_or_init(|| Regex::new(r"^\d+[.)]\s+(.+)$").unwrap());
        let tbl_sep_re = TABLE_SEP_RE
            .get_or_init(|| Regex::new(r"^\|?\s*:?-{3,}:?\s*(\|\s*:?-{3,}:?\s*)+\|?$").unwrap());

        let normalized = markdown.replace("\r\n", "\n");
        let lines: Vec<&str> = normalized.split('\n').collect();
        let mut out = String::new();
        let mut in_code = false;
        let mut code_lang = String::new();
        let mut code_buf = String::new();
        let mut in_ul = false;
        let mut in_ol = false;

        let close_lists = |s: &mut String, ul: &mut bool, ol: &mut bool| {
            if *ul {
                s.push_str("</ul>\n");
                *ul = false;
            }
            if *ol {
                s.push_str("</ol>\n");
                *ol = false;
            }
        };

        let mut i = 0;
        while i < lines.len() {
            let line = lines[i];
            if line.trim_start().starts_with("```") {
                if !in_code {
                    close_lists(&mut out, &mut in_ul, &mut in_ol);
                    in_code = true;
                    code_lang = line.trim_start()[3..].trim().to_string();
                    code_buf.clear();
                } else {
                    let cls = if code_lang.is_empty() {
                        String::new()
                    } else {
                        format!(
                            " class=\"language-{}\"",
                            html_escape::encode_double_quoted_attribute(&code_lang)
                        )
                    };
                    out.push_str(&format!(
                        "<pre><code{cls}>{}</code></pre>\n",
                        html_escape::encode_text(&code_buf)
                    ));
                    in_code = false;
                }
                i += 1;
                continue;
            }
            if in_code {
                if !code_buf.is_empty() {
                    code_buf.push('\n');
                }
                code_buf.push_str(line);
                i += 1;
                continue;
            }

            let trimmed = line.trim();
            if trimmed.is_empty() {
                close_lists(&mut out, &mut in_ul, &mut in_ol);
                i += 1;
                continue;
            }
            if rule_re.is_match(trimmed) {
                close_lists(&mut out, &mut in_ul, &mut in_ol);
                out.push_str("<hr>\n");
                i += 1;
                continue;
            }
            if let Some(caps) = heading_re.captures(trimmed) {
                close_lists(&mut out, &mut in_ul, &mut in_ol);
                let lvl = caps.get(1).unwrap().as_str().len();
                let txt = Self::format_inline(caps.get(2).unwrap().as_str());
                out.push_str(&format!("<h{lvl}>{txt}</h{lvl}>\n"));
                i += 1;
                continue;
            }
            if let Some(rest) = trimmed.strip_prefix("> ") {
                close_lists(&mut out, &mut in_ul, &mut in_ol);
                out.push_str(&format!(
                    "<blockquote><p>{}</p></blockquote>\n",
                    Self::format_inline(rest)
                ));
                i += 1;
                continue;
            }
            if trimmed.contains('|') && i + 1 < lines.len() && tbl_sep_re.is_match(lines[i + 1].trim()) {
                close_lists(&mut out, &mut in_ul, &mut in_ol);
                out.push_str("<div class=\"office-wide\"><table><thead><tr>");
                for cell in trimmed.trim_matches('|').split('|') {
                    out.push_str(&format!("<th>{}</th>", Self::format_inline(cell.trim())));
                }
                out.push_str("</tr></thead><tbody>\n");
                i += 2;
                while i < lines.len() && lines[i].trim().contains('|') {
                    out.push_str("<tr>");
                    for cell in lines[i].trim().trim_matches('|').split('|') {
                        out.push_str(&format!("<td>{}</td>", Self::format_inline(cell.trim())));
                    }
                    out.push_str("</tr>\n");
                    i += 1;
                }
                out.push_str("</tbody></table></div>\n");
                continue;
            }
            if let Some(caps) = ul_re.captures(trimmed) {
                if in_ol {
                    out.push_str("</ol>\n");
                    in_ol = false;
                }
                if !in_ul {
                    out.push_str("<ul>\n");
                    in_ul = true;
                }
                let text = caps.get(1).unwrap().as_str();
                if let Some(rest) = text.strip_prefix("[ ] ") {
                    out.push_str(&format!(
                        "<li><input type=\"checkbox\" disabled> {}</li>\n",
                        Self::format_inline(rest)
                    ));
                } else if text.to_ascii_lowercase().starts_with("[x] ") {
                    out.push_str(&format!(
                        "<li><input type=\"checkbox\" checked disabled> {}</li>\n",
                        Self::format_inline(&text[4..])
                    ));
                } else {
                    out.push_str(&format!("<li>{}</li>\n", Self::format_inline(text)));
                }
                i += 1;
                continue;
            }
            if let Some(caps) = ol_re.captures(trimmed) {
                if in_ul {
                    out.push_str("</ul>\n");
                    in_ul = false;
                }
                if !in_ol {
                    out.push_str("<ol>\n");
                    in_ol = true;
                }
                let text = caps.get(1).unwrap().as_str();
                out.push_str(&format!("<li>{}</li>\n", Self::format_inline(text)));
                i += 1;
                continue;
            }

            close_lists(&mut out, &mut in_ul, &mut in_ol);
            out.push_str(&format!("<p>{}</p>\n", Self::format_inline(trimmed)));
            i += 1;
        }
        if in_code {
            out.push_str(&format!(
                "<pre><code>{}</code></pre>\n",
                html_escape::encode_text(&code_buf)
            ));
        }
        close_lists(&mut out, &mut in_ul, &mut in_ol);
        out
    }

    pub fn format_inline(text: &str) -> String {
        static CODE_RE: OnceLock<Regex> = OnceLock::new();
        static LINK_RE: OnceLock<Regex> = OnceLock::new();
        static BOLD_RE: OnceLock<Regex> = OnceLock::new();
        static ITALIC_RE: OnceLock<Regex> = OnceLock::new();
        static STRIKE_RE: OnceLock<Regex> = OnceLock::new();

        let mut encoded = html_escape::encode_text(text).into_owned();
        let code_re = CODE_RE.get_or_init(|| Regex::new(r"`([^`]+)`").unwrap());
        encoded = code_re
            .replace_all(&encoded, "<code>$1</code>")
            .into_owned();

        let link_re = LINK_RE.get_or_init(|| Regex::new(r"\[([^\]]+)\]\(([^)\s]+)\)").unwrap());
        encoded = link_re
            .replace_all(&encoded, |caps: &regex::Captures| {
                let label = &caps[1];
                let raw_url = html_escape::decode_html_entities(&caps[2]);
                if let Ok(uri) = Url::parse(&raw_url) {
                    if matches!(uri.scheme(), "http" | "https" | "mailto") {
                        return format!(
                            "<a href=\"{}\" rel=\"noopener noreferrer\">{label}</a>",
                            html_escape::encode_double_quoted_attribute(uri.as_str())
                        );
                    }
                }
                label.to_string()
            })
            .into_owned();

        let bold_re = BOLD_RE.get_or_init(|| Regex::new(r"\*\*(.+?)\*\*|__(.+?)__").unwrap());
        encoded = bold_re
            .replace_all(&encoded, |caps: &regex::Captures| {
                let inner = caps.get(1).or_else(|| caps.get(2)).map(|m| m.as_str()).unwrap_or("");
                format!("<strong>{inner}</strong>")
            })
            .into_owned();

        let italic_re = ITALIC_RE.get_or_init(|| Regex::new(r"\*([^*\s][^*]*?)\*").unwrap());
        encoded = italic_re.replace_all(&encoded, "<em>$1</em>").into_owned();

        let strike_re = STRIKE_RE.get_or_init(|| Regex::new(r"~~(.+?)~~").unwrap());
        encoded = strike_re
            .replace_all(&encoded, "<del>$1</del>")
            .into_owned();
        encoded
    }
}

/// Pure Rust decoder for Mozilla/Zen `.jsonlz4` files ("mozLz40\0" + 4-byte LE size + LZ4 block).
pub struct MozLz4Codec;

impl MozLz4Codec {
    pub fn decompress(input: &[u8]) -> anyhow::Result<Vec<u8>> {
        if input.len() < 12 || &input[0..8] != b"mozLz40\0" {
            bail!("Not a valid mozLz40 payload.");
        }
        let expected_len = i32::from_le_bytes(input[8..12].try_into()?);
        if expected_len < 0 || expected_len > 128 * 1024 * 1024 {
            bail!("Invalid uncompressed size: {expected_len}");
        }
        let mut dst = vec![0u8; expected_len as usize];
        Self::decode_block(&input[12..], &mut dst)?;
        Ok(dst)
    }

    pub fn decode_block(src: &[u8], dst: &mut [u8]) -> anyhow::Result<()> {
        let (mut s, mut d) = (0usize, 0usize);
        while s < src.len() {
            let token = src[s];
            s += 1;
            let mut lit_len = (token >> 4) as usize;
            if lit_len == 15 {
                loop {
                    if s >= src.len() {
                        bail!("Truncated LZ4 literal length.");
                    }
                    let add = src[s] as usize;
                    s += 1;
                    lit_len += add;
                    if add != 255 {
                        break;
                    }
                }
            }
            if s + lit_len > src.len() || d + lit_len > dst.len() {
                bail!("LZ4 literal out of bounds.");
            }
            dst[d..d + lit_len].copy_from_slice(&src[s..s + lit_len]);
            s += lit_len;
            d += lit_len;

            if s >= src.len() {
                break;
            }
            if s + 2 > src.len() {
                bail!("Truncated LZ4 match offset.");
            }
            let offset = u16::from_le_bytes(src[s..s + 2].try_into()?) as usize;
            s += 2;
            if offset == 0 || offset > d {
                bail!("Invalid LZ4 match offset.");
            }
            let mut match_len = (token & 0x0F) as usize + 4;
            if (token & 0x0F) == 15 {
                loop {
                    if s >= src.len() {
                        bail!("Truncated LZ4 match length.");
                    }
                    let add = src[s] as usize;
                    s += 1;
                    match_len += add;
                    if add != 255 {
                        break;
                    }
                }
            }
            if d + match_len > dst.len() {
                bail!("LZ4 match out of bounds.");
            }
            for _ in 0..match_len {
                dst[d] = dst[d - offset];
                d += 1;
            }
        }
        Ok(())
    }
}

/// Netscape Bookmark HTML importer & exporter + Spaces HTML export.
pub struct NetscapeBookmarksCodec;

impl NetscapeBookmarksCodec {
    pub fn parse(html: &str) -> BookmarkNode {
        static TOKEN_RE: OnceLock<Regex> = OnceLock::new();
        static HREF_RE: OnceLock<Regex> = OnceLock::new();
        static TAG_RE: OnceLock<Regex> = OnceLock::new();

        let token_re = TOKEN_RE.get_or_init(|| {
            Regex::new(r"(?is)<H3\b([^>]*)>(.*?)</H3\s*>|<A\b([^>]*)>(.*?)</A\s*>|<(/?)DL\b[^>]*>")
                .unwrap()
        });
        let href_re = HREF_RE.get_or_init(|| {
            Regex::new(r#"(?i)HREF\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))"#).unwrap()
        });
        let tag_re = TAG_RE.get_or_init(|| Regex::new(r"<[^>]+>").unwrap());

        let mut stack = vec![BookmarkNode::folder("Bookmarks")];
        let mut pending_folder: Option<BookmarkNode> = None;

        for caps in token_re.captures_iter(html) {
            if let (Some(attrs_m), Some(inner_m)) = (caps.get(1), caps.get(2)) {
                let clean = tag_re.replace_all(inner_m.as_str(), "");
                let text = html_escape::decode_html_entities(&clean).trim().to_string();
                let _ = attrs_m;
                let folder = BookmarkNode::folder(if text.is_empty() { "Folder" } else { &text });
                pending_folder = Some(folder.clone());
                stack.last_mut().unwrap().children.push(folder);
            } else if let (Some(attrs_m), Some(inner_m)) = (caps.get(3), caps.get(4)) {
                let attrs = attrs_m.as_str();
                let clean = tag_re.replace_all(inner_m.as_str(), "");
                let text = html_escape::decode_html_entities(&clean).trim().to_string();
                if let Some(hc) = href_re.captures(attrs) {
                    let raw_href = hc
                        .get(1)
                        .or_else(|| hc.get(2))
                        .or_else(|| hc.get(3))
                        .map(|m| m.as_str())
                        .unwrap_or("");
                    let href = html_escape::decode_html_entities(raw_href);
                    if let Ok(uri) = Url::parse(&href) {
                        if uri.scheme() == "http" || uri.scheme() == "https" {
                            let title = if text.is_empty() {
                                uri.host_str().unwrap_or("Bookmark").to_string()
                            } else {
                                text
                            };
                            stack
                                .last_mut()
                                .unwrap()
                                .children
                                .push(BookmarkNode::link(title, uri.as_str()));
                        }
                    }
                }
            } else if let Some(slash) = caps.get(5) {
                let is_closing = slash.as_str() == "/";
                if !is_closing {
                    if let Some(pf) = pending_folder.take() {
                        stack.push(pf);
                    }
                } else if stack.len() > 1 {
                    let finished = stack.pop().unwrap();
                    // Sync completed children back into the pushed copy inside parent
                    if let Some(parent) = stack.last_mut() {
                        if let Some(last) = parent.children.iter_mut().rev().find(|c| c.id == finished.id) {
                            last.children = finished.children;
                        }
                    }
                    pending_folder = None;
                }
            }
        }
        // Collapse any remaining unclosed folders cleanly
        while stack.len() > 1 {
            let finished = stack.pop().unwrap();
            if let Some(parent) = stack.last_mut() {
                if let Some(last) = parent.children.iter_mut().rev().find(|c| c.id == finished.id) {
                    last.children = finished.children;
                }
            }
        }
        stack.pop().unwrap()
    }

    pub fn export_bookmarks_html(root: &BookmarkNode) -> String {
        let mut sb = String::from(
            "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n<TITLE>Bookmarks</TITLE><H1>Bookmarks</H1>\n<DL><p>\n",
        );
        for child in &root.children {
            Self::write_bookmark_node(&mut sb, child, "  ");
        }
        sb.push_str("</DL><p>\n");
        sb
    }

    fn write_bookmark_node(sb: &mut String, node: &BookmarkNode, indent: &str) {
        if node.is_folder() {
            sb.push_str(&format!(
                "{indent}<DT><H3>{}</H3>\n{indent}<DL><p>\n",
                html_escape::encode_text(&node.title)
            ));
            for child in &node.children {
                Self::write_bookmark_node(sb, child, &format!("{indent}  "));
            }
            sb.push_str(&format!("{indent}</DL><p>\n"));
        } else if let Some(ref url) = node.url {
            sb.push_str(&format!(
                "{indent}<DT><A HREF=\"{}\">{}</A>\n",
                html_escape::encode_double_quoted_attribute(url),
                html_escape::encode_text(&node.title)
            ));
        }
    }

    pub fn export_spaces_html(spaces: &[Space], all_tabs: &[TabItem], folders: &[PinFolder]) -> String {
        let mut sb = String::from(
            "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n<TITLE>Spaces</TITLE><H1>Spaces</H1>\n<DL><p>\n",
        );
        for sp in spaces {
            sb.push_str(&format!(
                "  <DT><H3>{}</H3>\n  <DL><p>\n",
                html_escape::encode_text(&sp.name)
            ));
            let space_tabs: Vec<&TabItem> = all_tabs
                .iter()
                .filter(|t| t.space_id == sp.id && !t.is_private)
                .collect();
            for pin in space_tabs
                .iter()
                .filter(|t| t.is_pinned && t.pin_folder_id.is_none())
            {
                let url = pin.pin_home_url.as_deref().unwrap_or(&pin.url);
                sb.push_str(&format!(
                    "    <DT><A HREF=\"{}\">{}</A>\n",
                    html_escape::encode_double_quoted_attribute(url),
                    html_escape::encode_text(pin.display_title())
                ));
            }
            for folder in folders
                .iter()
                .filter(|f| f.space_id == sp.id && f.parent_id.is_none())
            {
                Self::write_pin_folder(&mut sb, folder, folders, &space_tabs, "    ");
            }
            let loose: Vec<&&TabItem> = space_tabs
                .iter()
                .filter(|t| !t.is_pinned && !t.url.to_ascii_lowercase().starts_with("search://"))
                .collect();
            if !loose.is_empty() {
                sb.push_str("    <DT><H3>Open Tabs</H3>\n    <DL><p>\n");
                for t in loose {
                    sb.push_str(&format!(
                        "      <DT><A HREF=\"{}\">{}</A>\n",
                        html_escape::encode_double_quoted_attribute(&t.url),
                        html_escape::encode_text(t.display_title())
                    ));
                }
                sb.push_str("    </DL><p>\n");
            }
            sb.push_str("  </DL><p>\n");
        }
        sb.push_str("</DL><p>\n");
        sb
    }

    fn write_pin_folder(
        sb: &mut String,
        folder: &PinFolder,
        all_folders: &[PinFolder],
        space_tabs: &[&TabItem],
        indent: &str,
    ) {
        sb.push_str(&format!(
            "{indent}<DT><H3>{}</H3>\n{indent}<DL><p>\n",
            html_escape::encode_text(&folder.name)
        ));
        for pin in space_tabs
            .iter()
            .filter(|t| t.is_pinned && t.pin_folder_id == Some(folder.id))
        {
            let url = pin.pin_home_url.as_deref().unwrap_or(&pin.url);
            sb.push_str(&format!(
                "{indent}  <DT><A HREF=\"{}\">{}</A>\n",
                html_escape::encode_double_quoted_attribute(url),
                html_escape::encode_text(pin.display_title())
            ));
        }
        for sub in all_folders.iter().filter(|f| f.parent_id == Some(folder.id)) {
            Self::write_pin_folder(sb, sub, all_folders, space_tabs, &format!("{indent}  "));
        }
        sb.push_str(&format!("{indent}</DL><p>\n"));
    }
}

/// RFC-4180 password CSV codec compatible with Chrome, Edge, Firefox, Safari, Bitwarden, 1Password.
pub struct PasswordCsvCodec;

impl PasswordCsvCodec {
    pub fn parse(csv: &str) -> Vec<CredentialRecord> {
        let rows = Self::parse_rows(csv);
        let mut result = Vec::new();
        if rows.len() < 2 {
            return result;
        }
        let headers: Vec<String> = rows[0]
            .iter()
            .map(|h| h.trim().to_ascii_lowercase())
            .collect();
        let url_idx = Self::find_index(&headers, &["url", "origin", "website", "hostname"]);
        let user_idx = Self::find_index(&headers, &["username", "login_username", "user", "email"]);
        let pass_idx = Self::find_index(&headers, &["password", "login_password", "pass"]);
        let (Some(ui), Some(pi)) = (url_idx, pass_idx) else {
            return result;
        };

        let now = chrono::Utc::now();
        for r in &rows[1..] {
            if ui >= r.len() || pi >= r.len() {
                continue;
            }
            let raw_url = r[ui].trim();
            let password = &r[pi];
            let username = user_idx
                .and_then(|idx| r.get(idx))
                .map(|s| s.trim().to_string())
                .unwrap_or_default();
            if raw_url.is_empty() || password.is_empty() {
                continue;
            }
            let host = Self::normalize_host(raw_url);
            if host.is_empty() {
                continue;
            }
            result.push(CredentialRecord {
                id: Uuid::new_v4(),
                host,
                username,
                password: password.clone(),
                created_utc: now,
                last_used_utc: now,
            });
        }
        result
    }

    pub fn export(records: &[CredentialRecord]) -> String {
        let mut sb = String::from("name,url,username,password\n");
        for r in records {
            sb.push_str(&format!(
                "{},{},{},{}\n",
                Self::escape(&r.host),
                Self::escape(&format!("https://{}", r.host)),
                Self::escape(&r.username),
                Self::escape(&r.password)
            ));
        }
        sb
    }

    fn normalize_host(raw: &str) -> String {
        if let Ok(u) = Url::parse(raw) {
            if let Some(h) = u.host_str() {
                return h.to_ascii_lowercase();
            }
        }
        if let Ok(u) = Url::parse(&format!("https://{raw}")) {
            if let Some(h) = u.host_str() {
                return h.to_ascii_lowercase();
            }
        }
        raw.to_ascii_lowercase()
    }

    fn find_index(headers: &[String], names: &[&str]) -> Option<usize> {
        for n in names {
            if let Some(pos) = headers.iter().position(|h| h == n) {
                return Some(pos);
            }
        }
        None
    }

    fn escape(s: &str) -> String {
        // Neutralize spreadsheet formula injection (=, +, -, @, tab, CR) before RFC-4180 quoting.
        let safe = if s.starts_with(['=', '+', '-', '@', '\t', '\r']) {
            format!("'{s}")
        } else {
            s.to_string()
        };
        if !safe.contains([',', '"', '\r', '\n']) {
            return safe;
        }
        format!("\"{}\"", safe.replace('"', "\"\""))
    }

    fn parse_rows(input: &str) -> Vec<Vec<String>> {
        let mut rows = Vec::new();
        let mut row = Vec::new();
        let mut field = String::new();
        let mut in_quotes = false;
        let chars: Vec<char> = input.chars().collect();
        let mut i = 0;

        while i < chars.len() {
            let c = chars[i];
            if in_quotes {
                if c == '"' {
                    if i + 1 < chars.len() && chars[i + 1] == '"' {
                        field.push('"');
                        i += 1;
                    } else {
                        in_quotes = false;
                    }
                } else {
                    field.push(c);
                }
            } else if c == '"' {
                in_quotes = true;
            } else if c == ',' {
                row.push(std::mem::take(&mut field));
            } else if c == '\r' || c == '\n' {
                if c == '\r' && i + 1 < chars.len() && chars[i + 1] == '\n' {
                    i += 1;
                }
                row.push(std::mem::take(&mut field));
                if row.iter().any(|x| !x.is_empty()) {
                    rows.push(std::mem::take(&mut row));
                } else {
                    row.clear();
                }
            } else {
                field.push(c);
            }
            i += 1;
        }
        if !field.is_empty() || !row.is_empty() {
            row.push(field);
            rows.push(row);
        }
        rows
    }
}

/// Discovers and parses RSS 2.0 and Atom 1.0 feeds (2 MB safety limit).
pub struct RssAtomFeedParser;

impl RssAtomFeedParser {
    pub const MAX_FEED_BYTES: usize = 2 * 1024 * 1024;

    pub fn discover_feed_url(html: &str, base_url: &Url) -> Option<String> {
        static LINK_RE: OnceLock<Regex> = OnceLock::new();
        static ATTR_RE: OnceLock<Regex> = OnceLock::new();

        let link_re = LINK_RE.get_or_init(|| Regex::new(r"(?i)<link\b[^>]*>").unwrap());
        let attr_re = ATTR_RE.get_or_init(|| {
            Regex::new(r#"([A-Za-z_:][-A-Za-z0-9_:.]*)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'>]+))"#)
                .unwrap()
        });

        let get_attr = |tag: &str, name: &str| -> Option<String> {
            for caps in attr_re.captures_iter(tag) {
                if caps[1].eq_ignore_ascii_case(name) {
                    return caps
                        .get(2)
                        .or_else(|| caps.get(3))
                        .or_else(|| caps.get(4))
                        .map(|m| m.as_str().to_string());
                }
            }
            None
        };

        for m in link_re.find_iter(html) {
            let tag = m.as_str();
            let rel = get_attr(tag, "rel");
            let ty = get_attr(tag, "type").map(|s| s.to_ascii_lowercase());
            let href = get_attr(tag, "href");
            let (Some(href), Some(ty)) = (href, ty) else {
                continue;
            };
            if let Some(ref r) = rel {
                if !r.to_ascii_lowercase().contains("alternate") {
                    continue;
                }
            }
            if matches!(
                ty.as_str(),
                "application/rss+xml" | "application/atom+xml" | "application/xml" | "text/xml"
            ) {
                let decoded = html_escape::decode_html_entities(&href);
                if let Ok(resolved) = base_url.join(&decoded) {
                    if resolved.scheme() == "http" || resolved.scheme() == "https" {
                        return Some(resolved.to_string());
                    }
                }
            }
        }
        None
    }

    pub fn parse(xml: &str, base_url: Option<&Url>) -> Option<(String, Vec<FeedItem>)> {
        if xml.trim().is_empty() {
            return None;
        }
        let doc = roxmltree::Document::parse(xml).ok()?;
        let root = doc.root_element();

        // Atom 1.0
        if root.tag_name().name().eq_ignore_ascii_case("feed") {
            let feed_title = root
                .children()
                .find(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case("title"))
                .and_then(|n| n.text())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("Live Feed")
                .to_string();
            let mut items = Vec::new();
            for entry in root
                .children()
                .filter(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case("entry"))
                .take(50)
            {
                let title = entry
                    .children()
                    .find(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case("title"))
                    .and_then(|n| n.text())
                    .map(str::trim)
                    .unwrap_or("(Untitled)");
                let id = entry
                    .children()
                    .find(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case("id"))
                    .and_then(|n| n.text())
                    .map(str::trim)
                    .map(str::to_string)
                    .unwrap_or_else(|| Uuid::new_v4().simple().to_string());
                let links: Vec<roxmltree::Node> = entry
                    .children()
                    .filter(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case("link"))
                    .collect();
                let link_el = links
                    .iter()
                    .find(|l| l.attribute("rel").unwrap_or("alternate") == "alternate")
                    .or_else(|| links.first());
                if let Some(link) = link_el
                    .and_then(|l| l.attribute("href"))
                    .and_then(|h| Self::resolve_link(h, base_url))
                {
                    items.push(FeedItem {
                        id,
                        title: html_escape::decode_html_entities(title).into_owned(),
                        link,
                    });
                }
            }
            return Some((feed_title, items));
        }

        // RSS 2.0 / RDF
        let channel = root
            .children()
            .find(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case("channel"))?;
        let feed_title = channel
            .children()
            .find(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case("title"))
            .and_then(|n| n.text())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Live Feed")
            .to_string();
        let mut items = Vec::new();
        for item in channel
            .children()
            .filter(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case("item"))
            .take(50)
        {
            let title = item
                .children()
                .find(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case("title"))
                .and_then(|n| n.text())
                .map(str::trim)
                .unwrap_or("(Untitled)");
            let link_raw = item
                .children()
                .find(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case("link"))
                .and_then(|n| n.text())
                .map(str::trim);
            let guid_raw = item
                .children()
                .find(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case("guid"))
                .and_then(|n| n.text())
                .map(str::trim);
            let link = link_raw
                .and_then(|l| Self::resolve_link(l, base_url))
                .or_else(|| guid_raw.and_then(|g| Self::resolve_link(g, base_url)));
            if let Some(link) = link {
                let id = guid_raw
                    .or(link_raw)
                    .map(str::to_string)
                    .unwrap_or_else(|| Uuid::new_v4().simple().to_string());
                items.push(FeedItem {
                    id,
                    title: html_escape::decode_html_entities(title).into_owned(),
                    link,
                });
            }
        }
        Some((feed_title, items))
    }

    fn resolve_link(raw: &str, base_url: Option<&Url>) -> Option<String> {
        let t = raw.trim();
        if t.is_empty() {
            return None;
        }
        if let Ok(abs) = Url::parse(t) {
            if abs.scheme() == "http" || abs.scheme() == "https" {
                return Some(abs.to_string());
            }
        }
        if let Some(base) = base_url {
            if let Ok(rel) = base.join(t) {
                if rel.scheme() == "http" || rel.scheme() == "https" {
                    return Some(rel.to_string());
                }
            }
        }
        None
    }
}
