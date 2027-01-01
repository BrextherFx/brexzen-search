use std::sync::{Arc, Mutex};
use brex_core::security::SecretProtector;
use brex_win::dpapi::DpapiSecretProtector;
use brex_win::hotkeys::GlobalHotKeyService;
use brex_win::ipc::SingleInstancePipe;
use brex_win::scripts;
use brex_win::system::ProtocolRegistrationService;
use brex_win::watchers::PowerSessionMonitor;
use uuid::Uuid;

#[test]
fn dpapi_roundtrip_and_scripts_embedded() {
    let p = DpapiSecretProtector;
    let cipher = p.protect(b"super-secret-token").unwrap();
    assert_ne!(cipher, b"super-secret-token");
    let plain = p.unprotect(&cipher).unwrap();
    assert_eq!(plain, b"super-secret-token");

    assert_eq!(scripts::all_document_created_scripts().len(), 16);
    assert!(scripts::MEDIA_SNIFFER_JS.contains("media_detected"));
    assert!(scripts::SNAP_JS.contains("startAreaCapture"));
    assert!(scripts::DEVTOOLS_SKIN_CSS.contains("::-webkit-scrollbar"));
}

#[test]
fn hotkey_parsing_and_power_and_registry() {
    let (mods, vk) = GlobalHotKeyService::try_parse_shortcut("Ctrl+Shift+Space").unwrap();
    assert!(mods != 0);
    assert_eq!(vk, 0x20);
    assert!(GlobalHotKeyService::try_parse_shortcut("invalidkey").is_none());

    // Power check must return cleanly without panic
    let _ = PowerSessionMonitor::is_on_battery();
    let _ = ProtocolRegistrationService::is_default_http_browser();
}

#[tokio::test]
async fn single_instance_pipe_forwards_args() {
    let pipe_name = format!("BrexSearchTestPipe_{}", Uuid::new_v4().simple());
    let received: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let r_clone = received.clone();
    let notify = Arc::new(tokio::sync::Notify::new());
    let n_clone = notify.clone();

    let _server = SingleInstancePipe::start(Some(&pipe_name), move |args| {
        *r_clone.lock().unwrap() = args;
        n_clone.notify_one();
    });

    tokio::time::sleep(std::time::Duration::from_millis(80)).await;
    let ok = SingleInstancePipe::try_forward_to_existing(
        &["https://rust-lang.org/".to_string()],
        Some(&pipe_name),
    )
    .await;
    assert!(ok);

    tokio::time::timeout(std::time::Duration::from_secs(2), notify.notified())
        .await
        .unwrap();
    assert_eq!(*received.lock().unwrap(), vec!["https://rust-lang.org/"]);
}

#[test]
fn png_crop_roundtrip_scales_to_requested_region() {
    use brex_win::system::{crop_png_bytes, decode_png_rgba};

    let mut raw = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut raw, 24, 20);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().unwrap();
        let pixels = vec![0x7fu8; 24 * 20 * 4];
        writer.write_image_data(&pixels).unwrap();
    }

    let cropped = crop_png_bytes(&raw, 4, 3, 12, 9).expect("crop png");
    let (w, h, rgba) = decode_png_rgba(&cropped).expect("decode cropped");
    assert_eq!((w, h), (12, 9));
    assert_eq!(rgba.len(), 12 * 9 * 4);
}
