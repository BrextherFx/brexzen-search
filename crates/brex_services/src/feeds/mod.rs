use brex_core::models::PinFolder;
use brex_core::parsing::RssAtomFeedParser;
use chrono::Utc;
use url::Url;

pub struct LiveFolderPoller {
    http: reqwest::Client,
}

impl Default for LiveFolderPoller {
    fn default() -> Self {
        Self::new()
    }
}

impl LiveFolderPoller {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(12))
            .user_agent("BrexzenSearch/1.0")
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { http }
    }

    pub async fn refresh_folder(&self, folder: &mut PinFolder) -> bool {
        let Some(ref raw_url) = folder.feed_url.clone() else {
            return false;
        };
        if raw_url.trim().is_empty() {
            return false;
        }
        let Ok(base_uri) = Url::parse(raw_url) else {
            return false;
        };

        let Some(payload) = self.fetch_bounded(&base_uri).await else {
            return false;
        };

        if let Some((feed_title, items)) = RssAtomFeedParser::parse(&payload, Some(&base_uri)) {
            if folder.name.trim().is_empty() || folder.name == "Live Folder" {
                folder.name = feed_title;
            }
            folder.items = items;
            folder.last_feed_refresh_utc = Some(Utc::now());
            return true;
        }

        if let Some(discovered) = RssAtomFeedParser::discover_feed_url(&payload, &base_uri) {
            if let Ok(feed_uri) = Url::parse(&discovered) {
                if let Some(feed_xml) = self.fetch_bounded(&feed_uri).await {
                    if let Some((feed_title, items)) = RssAtomFeedParser::parse(&feed_xml, Some(&feed_uri)) {
                        folder.feed_url = Some(discovered);
                        if folder.name.trim().is_empty() || folder.name == "Live Folder" {
                            folder.name = feed_title;
                        }
                        folder.items = items;
                        folder.last_feed_refresh_utc = Some(Utc::now());
                        return true;
                    }
                }
            }
        }
        false
    }

    async fn fetch_bounded(&self, url: &Url) -> Option<String> {
        let resp = self.http.get(url.as_str()).send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let bytes = resp.bytes().await.ok()?;
        let capped = &bytes[..bytes.len().min(RssAtomFeedParser::MAX_FEED_BYTES)];
        Some(String::from_utf8_lossy(capped).into_owned())
    }
}
