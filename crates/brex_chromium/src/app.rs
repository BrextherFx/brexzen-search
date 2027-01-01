use std::sync::{Arc, RwLock};

use brex_core::models::{PerformanceProfile, ProxyMode};
use brex_ipc::EngineEvent;
use cef::*;
use cef::sys::cef_scheme_options_t;
use tokio::sync::mpsc;

use crate::scheme::{BrexSchemeFactory, SharedAssetRegistry};

pub const BREX_SCHEME: &str = "brex";
pub const BREX_SHELL_HOST: &str = "app";
pub const BREX_SHELL_ORIGIN: &str = "brex://app/";
pub const MSG_SHELL: &str = "brex_shell_msg";
pub const MSG_PAGE: &str = "brex_page_msg";

#[derive(Clone)]
pub struct AppBridgeConfig {
    pub proxy_mode: ProxyMode,
    pub proxy_host: String,
    pub proxy_port: u16,
    pub hardware_acceleration: bool,
    pub enable_sandbox: bool,
    pub performance_profile: Arc<RwLock<PerformanceProfile>>,
    pub assets: SharedAssetRegistry,
    pub event_tx: mpsc::UnboundedSender<EngineEvent>,
    pub wake_ui: Arc<dyn Fn() + Send + Sync>,
}

wrap_v8_handler! {
    pub struct NativePostV8Handler {
        frame: Frame,
        msg_name: String,
    }

    impl V8Handler {
        fn execute(
            &self,
            name: Option<&CefString>,
            _object: Option<&mut V8Value>,
            arguments: Option<&[Option<V8Value>]>,
            retval: Option<&mut Option<V8Value>>,
            _exception: Option<&mut CefString>,
        ) -> i32 {
            let fn_name = name.map(|n| n.to_string()).unwrap_or_default();
            if fn_name != "postMessage" {
                return 0;
            }
            let payload = arguments
                .and_then(|args| args.first())
                .and_then(|arg| arg.as_ref())
                .map(|val| CefString::from(&val.string_value()).to_string())
                .unwrap_or_default();
            if let Some(mut msg) = process_message_create(Some(&CefString::from(self.msg_name.as_str()))) {
                if let Some(list) = msg.argument_list() {
                    let _ = list.set_string(0, Some(&CefString::from(payload.as_str())));
                }
                self.frame.send_process_message(ProcessId::BROWSER, Some(&mut msg));
            }
            if let Some(ret) = retval {
                *ret = cef::v8_value_create_undefined();
            }
            1
        }
    }
}

wrap_render_process_handler! {
    pub struct BrexRenderProcessHandler {
        _marker: (),
    }

    impl RenderProcessHandler {
        fn on_context_created(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            context: Option<&mut V8Context>,
        ) {
            let Some(frame) = frame else { return; };
            let Some(ctx) = context else { return; };
            let url = CefString::from(&frame.url()).to_string();
            let is_shell_origin = url.starts_with(BREX_SHELL_ORIGIN);

            let Some(global) = ctx.global() else { return; };
            let frame_owned = frame.clone();

            if is_shell_origin {
                // Trusted React shell ONLY: receives privileged window.brexChrome.postMessage(...)
                if let Some(bridge_obj) = v8_value_create_object(None, None) {
                    let mut handler = NativePostV8Handler::new(frame_owned, MSG_SHELL.to_string());
                    if let Some(mut post_fn) =
                        v8_value_create_function(Some(&CefString::from("postMessage")), Some(&mut handler))
                    {
                        let _ = bridge_obj.set_value_bykey(
                            Some(&CefString::from("postMessage")),
                            Some(&mut post_fn),
                            cef::sys::cef_v8_propertyattribute_t::V8_PROPERTY_ATTRIBUTE_READONLY.into(),
                        );
                    }
                    let mut obj_val = bridge_obj;
                    let _ = global.set_value_bykey(
                        Some(&CefString::from("brexChrome")),
                        Some(&mut obj_val),
                        cef::sys::cef_v8_propertyattribute_t::V8_PROPERTY_ATTRIBUTE_READONLY.into(),
                    );
                }
            } else if frame.is_main() != 0 {
                // Untrusted web pages: isolated non-privileged window.brexPage.postMessage(...)
                if let Some(page_obj) = v8_value_create_object(None, None) {
                    let mut handler = NativePostV8Handler::new(frame_owned, MSG_PAGE.to_string());
                    if let Some(mut post_fn) =
                        v8_value_create_function(Some(&CefString::from("postMessage")), Some(&mut handler))
                    {
                        let _ = page_obj.set_value_bykey(
                            Some(&CefString::from("postMessage")),
                            Some(&mut post_fn),
                            cef::sys::cef_v8_propertyattribute_t::V8_PROPERTY_ATTRIBUTE_READONLY.into(),
                        );
                    }
                    let mut obj_val = page_obj;
                    let _ = global.set_value_bykey(
                        Some(&CefString::from("brexPage")),
                        Some(&mut obj_val),
                        cef::sys::cef_v8_propertyattribute_t::V8_PROPERTY_ATTRIBUTE_READONLY.into(),
                    );
                }
            }
        }
    }
}

wrap_browser_process_handler! {
    pub struct BrexBrowserProcessHandler {
        assets: SharedAssetRegistry,
        event_tx: mpsc::UnboundedSender<EngineEvent>,
        wake_ui: Arc<dyn Fn() + Send + Sync>,
    }

    impl BrowserProcessHandler {
        fn on_context_initialized(&self) {
            let mut factory = BrexSchemeFactory::new(self.assets.clone());
            let _ = register_scheme_handler_factory(
                Some(&CefString::from(BREX_SCHEME)),
                Some(&CefString::from(BREX_SHELL_HOST)),
                Some(&mut factory),
            );
            let mut factory_any = BrexSchemeFactory::new(self.assets.clone());
            let _ = register_scheme_handler_factory(
                Some(&CefString::from(BREX_SCHEME)),
                None,
                Some(&mut factory_any),
            );
            let _ = self.event_tx.send(EngineEvent::EngineReady);
            (self.wake_ui)();
        }

        fn on_schedule_message_pump_work(&self, delay_ms: i64) {
            if delay_ms <= 20 {
                (self.wake_ui)();
            }
        }
    }
}

wrap_app! {
    pub struct BrexCefApp {
        cfg: AppBridgeConfig,
    }

    impl App {
        fn on_before_command_line_processing(
            &self,
            process_type: Option<&CefString>,
            command_line: Option<&mut CommandLine>,
        ) {
            let is_browser = process_type.map(|p| p.to_string().is_empty()).unwrap_or(true);
            if !is_browser {
                return;
            }
            let Some(cmd) = command_line else { return; };
            cmd.append_switch_with_value(
                Some(&CefString::from("autoplay-policy")),
                Some(&CefString::from("document-user-activation-required")),
            );
            cmd.append_switch(Some(&CefString::from("disable-direct-composition-video-overlays")));
            cmd.append_switch_with_value(
                Some(&CefString::from("disable-features")),
                Some(&CefString::from(
                    "CalculateNativeWinOcclusion,DirectCompositionUseNV12DecodeSwapChain,FedCm,FedCmWithoutWellKnownEnforcement,FedCmMultipleIdentityProviders,FedCmAutofill,FedCmButtonMode,FedCmAmbientMode,FedCmLightweightMode,FedCmDelegation,FedCmIdPRegistration,FedCmNavigationInterception,FedCmSegmentationPlatform",
                )),
            );
            cmd.append_switch_with_value(
                Some(&CefString::from("disable-blink-features")),
                Some(&CefString::from("FedCm")),
            );
            cmd.append_switch_with_value(
                Some(&CefString::from("enable-features")),
                Some(&CefString::from("QuickIntensiveWakeUpThrottlingAfterLoading,BackForwardCache")),
            );
            // Consolidate same-site tabs into fewer renderer processes and bound disk/renderer bloat
            cmd.append_switch(Some(&CefString::from("process-per-site")));
            cmd.append_switch(Some(&CefString::from("no-pings")));
            cmd.append_switch(Some(&CefString::from("disable-domain-reliability")));
            let perf = *self.cfg.performance_profile.read().unwrap();
            let proc_limit = perf.renderer_process_limit().to_string();
            cmd.append_switch_with_value(
                Some(&CefString::from("renderer-process-limit")),
                Some(&CefString::from(proc_limit.as_str())),
            );
            let cache_bytes = match perf {
                PerformanceProfile::LowMemory => "33554432",
                PerformanceProfile::Balanced => "67108864",
                PerformanceProfile::MaxSpeed => "134217728",
            };
            cmd.append_switch_with_value(
                Some(&CefString::from("disk-cache-size")),
                Some(&CefString::from(cache_bytes)),
            );
            if !self.cfg.hardware_acceleration {
                cmd.append_switch(Some(&CefString::from("disable-gpu")));
            }
            if !self.cfg.enable_sandbox {
                cmd.append_switch(Some(&CefString::from("no-sandbox")));
            }
            match self.cfg.proxy_mode {
                ProxyMode::Http
                    if !self.cfg.proxy_host.trim().is_empty() && self.cfg.proxy_port > 0 =>
                {
                    let val = format!("{}:{}", self.cfg.proxy_host.trim(), self.cfg.proxy_port);
                    cmd.append_switch_with_value(
                        Some(&CefString::from("proxy-server")),
                        Some(&CefString::from(val.as_str())),
                    );
                }
                ProxyMode::Socks5
                    if !self.cfg.proxy_host.trim().is_empty() && self.cfg.proxy_port > 0 =>
                {
                    let val = format!("socks5://{}:{}", self.cfg.proxy_host.trim(), self.cfg.proxy_port);
                    cmd.append_switch_with_value(
                        Some(&CefString::from("proxy-server")),
                        Some(&CefString::from(val.as_str())),
                    );
                }
                _ => {}
            }
        }

        fn on_register_custom_schemes(&self, registrar: Option<&mut SchemeRegistrar>) {
            let Some(reg) = registrar else { return; };
            let flags = cef_scheme_options_t::CEF_SCHEME_OPTION_STANDARD as i32
                | cef_scheme_options_t::CEF_SCHEME_OPTION_SECURE as i32
                | cef_scheme_options_t::CEF_SCHEME_OPTION_CORS_ENABLED as i32
                | cef_scheme_options_t::CEF_SCHEME_OPTION_FETCH_ENABLED as i32;
            let _ = reg.add_custom_scheme(Some(&CefString::from(BREX_SCHEME)), flags);
        }

        fn browser_process_handler(&self) -> Option<BrowserProcessHandler> {
            Some(BrexBrowserProcessHandler::new(
                self.cfg.assets.clone(),
                self.cfg.event_tx.clone(),
                self.cfg.wake_ui.clone(),
            ))
        }

        fn render_process_handler(&self) -> Option<RenderProcessHandler> {
            Some(BrexRenderProcessHandler::new(()))
        }
    }
}
