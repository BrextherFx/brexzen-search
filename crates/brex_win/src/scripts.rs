pub const AI_PAGE_JS: &str = include_str!("../scripts/ai_page.js");
pub const AUTO_SCROLL_JS: &str = include_str!("../scripts/auto_scroll.js");
pub const CURTAIN_JS: &str = include_str!("../scripts/curtain.js");
pub const DEVTOOLS_SKIN_CSS: &str = include_str!("../scripts/devtools_skin.css");
pub const DRAFTS_JS: &str = include_str!("../scripts/drafts.js");
pub const DUSK_JS: &str = include_str!("../scripts/dusk.js");
pub const FLOAT_JS: &str = include_str!("../scripts/float.js");
pub const FORMS_JS: &str = include_str!("../scripts/forms.js");
pub const LINK_HOVER_JS: &str = include_str!("../scripts/link_hover.js");
pub const MEDIA_SNIFFER_JS: &str = include_str!("../scripts/media_sniffer.js");
pub const MEET_PIP_JS: &str = include_str!("../scripts/meet_pip.js");
pub const PAGE_FIND_JS: &str = include_str!("../scripts/page_find.js");
pub const PAGE_HANDS_JS: &str = include_str!("../scripts/page_hands.js");
pub const READER_JS: &str = include_str!("../scripts/reader.js");
pub const SNAP_JS: &str = include_str!("../scripts/snap.js");
pub const VIDEO_KEYS_JS: &str = include_str!("../scripts/video_keys.js");
pub const YOUTUBE_ADS_JS: &str = include_str!("../scripts/youtube_ads.js");

pub fn all_document_created_scripts() -> &'static [&'static str] {
    &[
        LINK_HOVER_JS,
        VIDEO_KEYS_JS,
        AUTO_SCROLL_JS,
        PAGE_FIND_JS,
        FORMS_JS,
        DUSK_JS,
        CURTAIN_JS,
        FLOAT_JS,
        MEET_PIP_JS,
        SNAP_JS,
        MEDIA_SNIFFER_JS,
        AI_PAGE_JS,
        PAGE_HANDS_JS,
        YOUTUBE_ADS_JS,
        DRAFTS_JS,
        READER_JS,
    ]
}
