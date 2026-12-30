use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc, RwLock,
};

use cef::*;

/// Resolves bundled or live dev assets + favicons for `brex://app/...`.
pub trait ShellAssetProvider: Send + Sync {
    fn resolve(&self, path: &str, query: &str) -> Option<ShellAsset>;
}

#[derive(Debug, Clone)]
pub struct ShellAsset {
    pub bytes: Vec<u8>,
    pub mime_type: String,
    pub status_code: i32,
}

impl ShellAsset {
    pub fn ok(bytes: Vec<u8>, mime_type: impl Into<String>) -> Self {
        Self {
            bytes,
            mime_type: mime_type.into(),
            status_code: 200,
        }
    }

    pub fn not_found() -> Self {
        Self {
            bytes: b"Not Found".to_vec(),
            mime_type: "text/plain; charset=utf-8".to_string(),
            status_code: 404,
        }
    }
}

/// Default Phase 2 fallback shell asset provider before Phase 3 React UI bundle is wired.
pub struct DefaultShellAssets;

impl ShellAssetProvider for DefaultShellAssets {
    fn resolve(&self, path: &str, _query: &str) -> Option<ShellAsset> {
        let clean = match path {
            "" | "/" | "/index.html" => "/index.html",
            other => other,
        };
        if clean == "/index.html" {
            Some(ShellAsset::ok(
                PHASE2_PLACEHOLDER_HTML.as_bytes().to_vec(),
                "text/html",
            ))
        } else {
            None
        }
    }
}

const PHASE2_PLACEHOLDER_HTML: &str = r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <title>Brexzen Search Chromium Engine</title>
  <style>
    body { margin: 0; font-family: Segoe UI, system-ui, sans-serif; background: #141720; color: #e2e8f0; display: grid; place-items: center; height: 100vh; }
    .card { padding: 28px 32px; border-radius: 16px; background: rgba(255,255,255,0.06); border: 1px solid rgba(255,255,255,0.12); max-width: 520px; }
    h1 { margin: 0 0 8px; font-size: 20px; }
    p { margin: 0; color: #94a3b8; font-size: 13px; line-height: 1.5; }
  </style>
</head>
<body>
  <div class="card">
    <h1>Brexzen Search &mdash; Chromium Embedded Framework</h1>
    <p>Custom <code>brex://app/</code> scheme active. Awaiting React shell mount.</p>
  </div>
</body>
</html>"#;

/// Shared registry allowing runtime swapping from Phase 2 placeholder -> Vite React bundle.
#[derive(Clone)]
pub struct SharedAssetRegistry {
    provider: Arc<RwLock<Arc<dyn ShellAssetProvider>>>,
}

impl SharedAssetRegistry {
    pub fn new(provider: Arc<dyn ShellAssetProvider>) -> Self {
        Self {
            provider: Arc::new(RwLock::new(provider)),
        }
    }

    pub fn set_provider(&self, provider: Arc<dyn ShellAssetProvider>) {
        *self.provider.write().unwrap() = provider;
    }

    pub fn load(&self, url_str: &str) -> ShellAsset {
        let parsed = match url::Url::parse(url_str) {
            Ok(u) => u,
            Err(_) => return ShellAsset::not_found(),
        };
        let path = parsed.path();
        let query = parsed.query().unwrap_or("");
        self.provider
            .read()
            .unwrap()
            .resolve(path, query)
            .unwrap_or_else(ShellAsset::not_found)
    }
}

wrap_resource_handler! {
    pub struct MemoryResourceHandler {
        data: Arc<[u8]>,
        offset: Arc<AtomicUsize>,
        mime_type: String,
        status_code: i32,
    }

    impl ResourceHandler {
        fn open(
            &self,
            _request: Option<&mut Request>,
            handle_request: Option<&mut i32>,
            _callback: Option<&mut Callback>,
        ) -> i32 {
            if let Some(hr) = handle_request {
                *hr = 1;
            }
            1
        }

        fn response_headers(
            &self,
            response: Option<&mut Response>,
            response_length: Option<&mut i64>,
            _redirect_url: Option<&mut CefString>,
        ) {
            if let Some(resp) = response {
                resp.set_status(self.status_code);
                let text = if self.status_code == 200 { "OK" } else { "Not Found" };
                resp.set_status_text(Some(&CefString::from(text)));
                let pure_mime = self
                    .mime_type
                    .split(';')
                    .next()
                    .unwrap_or("application/octet-stream")
                    .trim();
                resp.set_mime_type(Some(&CefString::from(pure_mime)));
                if pure_mime.starts_with("text/")
                    || pure_mime == "application/javascript"
                    || pure_mime == "application/json"
                    || pure_mime == "image/svg+xml"
                {
                    resp.set_charset(Some(&CefString::from("utf-8")));
                }
                let mut headers = CefStringMultimap::new();
                headers.append("Cache-Control", "no-cache");
                headers.append("Access-Control-Allow-Origin", crate::app::BREX_SHELL_ORIGIN);
                headers.append(
                    "Content-Security-Policy",
                    "default-src 'self' brex:; script-src 'self' brex:; style-src 'self' 'unsafe-inline' brex:; img-src 'self' brex: data: blob: https:; font-src 'self' brex: data:; connect-src 'self' brex:; object-src 'none'; base-uri 'self'; form-action 'none'; frame-ancestors 'none';",
                );
                headers.append("X-Content-Type-Options", "nosniff");
                headers.append("Referrer-Policy", "no-referrer");
                resp.set_header_map(Some(&mut headers));
            }
            if let Some(len) = response_length {
                *len = self.data.len() as i64;
            }
        }

        fn read(
            &self,
            data_out: *mut u8,
            bytes_to_read: i32,
            bytes_read: Option<&mut i32>,
            _callback: Option<&mut ResourceReadCallback>,
        ) -> i32 {
            let Some(out_read) = bytes_read else {
                return 0;
            };
            if bytes_to_read <= 0 || data_out.is_null() {
                *out_read = 0;
                return 0;
            }
            let pos = self.offset.load(Ordering::SeqCst);
            if pos >= self.data.len() {
                *out_read = 0;
                return 0;
            }
            let remaining = self.data.len() - pos;
            let to_copy = remaining.min(bytes_to_read as usize);
            unsafe {
                std::ptr::copy_nonoverlapping(self.data.as_ptr().add(pos), data_out, to_copy);
            }
            self.offset.store(pos + to_copy, Ordering::SeqCst);
            *out_read = to_copy as i32;
            1
        }
    }
}

wrap_scheme_handler_factory! {
    pub struct BrexSchemeFactory {
        assets: SharedAssetRegistry,
    }

    impl SchemeHandlerFactory {
        fn create(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _scheme_name: Option<&CefString>,
            request: Option<&mut Request>,
        ) -> Option<ResourceHandler> {
            let url_str = request
                .map(|r| CefString::from(&r.url()).to_string())
                .unwrap_or_default();
            let asset = self.assets.load(&url_str);
            Some(MemoryResourceHandler::new(
                Arc::from(asset.bytes.into_boxed_slice()),
                Arc::new(AtomicUsize::new(0)),
                asset.mime_type,
                asset.status_code,
            ))
        }
    }
}
