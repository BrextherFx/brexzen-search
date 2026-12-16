use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn find_profile_dir(out_dir: &Path) -> Option<PathBuf> {
    out_dir
        .ancestors()
        .find(|p| p.file_name().and_then(|n| n.to_str()) == Some("build"))
        .and_then(|b| b.parent())
        .map(Path::to_path_buf)
}

fn copy_if_needed(src: &Path, dst: &Path) {
    if !src.is_file() {
        return;
    }
    let needs = match (fs::metadata(src), fs::metadata(dst)) {
        (Ok(sm), Ok(dm)) => sm.len() != dm.len(),
        (Ok(_), Err(_)) => true,
        _ => false,
    };
    if needs {
        if let Some(parent) = dst.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::copy(src, dst);
    }
}

fn find_rc_exe() -> Option<PathBuf> {
    let kits = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if !kits.is_dir() {
        return None;
    }
    let mut versions: Vec<PathBuf> = fs::read_dir(kits)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    versions.sort();
    versions.reverse();
    for ver in versions {
        let rc = ver.join("x64").join("rc.exe");
        if rc.is_file() {
            return Some(rc);
        }
    }
    None
}

fn main() {
    println!("cargo::rerun-if-changed=app.manifest");
    println!("cargo::rerun-if-changed=../../assets/icons/Search.ico");
    println!("cargo::rerun-if-changed=../../third_party/cef/bootstrap.exe");

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let ico_path = repo_root.join("assets").join("icons").join("Search.ico");
    let app_manifest = manifest_dir.join("app.manifest");

    println!("cargo::rerun-if-env-changed=BREX_CEF_LOCALES");
    let is_win_target = env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows");
    let has_cef_engine = env::var_os("CARGO_FEATURE_CEF_ENGINE").is_some();
    let has_lite_webview2 = env::var_os("CARGO_FEATURE_LITE_WEBVIEW2").is_some();

    if is_win_target {
    // 1. Compile Search.ico + VERSIONINFO into BrexzenSearch.dll (CEF) and BrexzenSearchLite.exe (Lite)
    let version = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "1.0.46".to_string());
    let parts: Vec<u16> = version
        .split('.')
        .filter_map(|s| s.parse().ok())
        .chain(std::iter::repeat(0))
        .take(4)
        .collect();
    let v_commas = format!("{},{},{},{}", parts[0], parts[1], parts[2], parts[3]);
    let orig_name = if has_lite_webview2 && !has_cef_engine {
        "BrexzenSearchLite.exe"
    } else {
        "BrexzenSearch.dll"
    };

    let rc_content = format!(
        r#"1 ICON "{ico}"
1 VERSIONINFO
 FILEVERSION {v_commas}
 PRODUCTVERSION {v_commas}
 FILEFLAGSMASK 0x3fL
 FILEFLAGS 0x0L
 FILEOS 0x40004L
 FILETYPE 0x1L
 FILESUBTYPE 0x0L
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904b0"
        BEGIN
            VALUE "CompanyName", "Brexzen Search Contributors"
            VALUE "FileDescription", "Brexzen Search Browser"
            VALUE "FileVersion", "{version}"
            VALUE "InternalName", "BrexzenSearch"
            VALUE "OriginalFilename", "{orig_name}"
            VALUE "ProductName", "Brexzen Search"
            VALUE "ProductVersion", "{version}"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x409, 1200
    END
END
"#,
        ico = ico_path.to_string_lossy().replace('\\', "\\\\")
    );
    let rc_path = out_dir.join("brex_app.rc");
    let res_path = out_dir.join("brex_app.res");
    let _ = fs::write(&rc_path, rc_content);
    if let Some(rc_exe) = find_rc_exe() {
        let status = Command::new(rc_exe)
            .args(["/nologo", "/fo"])
            .arg(&res_path)
            .arg(&rc_path)
            .status()
            .expect("failed to run rc.exe");
        assert!(
            status.success() && res_path.is_file(),
            "rc.exe failed compiling brex_app.rc (exit={:?})",
            status.code()
        );
        if has_cef_engine {
            println!("cargo::rustc-link-arg-cdylib={}", res_path.display());
        }
        if has_lite_webview2 {
            println!(
                "cargo::rustc-link-arg-bin=BrexzenSearchLite={}",
                res_path.display()
            );
        }
    } else {
        panic!("Windows SDK rc.exe not found; cannot embed icon and version resources");
    }

    // 2. Stage Chromium's sandbox bootstrap executable + runtime beside BrexzenSearch.dll ONLY when `cef-engine` is enabled.
    //    Embed Search.ico directly into BrexzenSearch.exe so shortcuts, Explorer, and Taskbar use the Liquid Glass logo.
    //    Stage only requested locales (default: en-US.pak) instead of all 220 locale packs (~50 MB saved).
    if has_cef_engine {
        if let Some(target_dir) = find_profile_dir(&out_dir) {
            let cef_dir = env::var("CEF_PATH")
                .map(PathBuf::from)
                .map(|p| if p.is_absolute() { p } else { repo_root.join(p) })
                .unwrap_or_else(|_| repo_root.join("third_party").join("cef"));
            let exe_dst = target_dir.join("BrexzenSearch.exe");
            let bootstrap_src = cef_dir.join("bootstrap.exe");
            if bootstrap_src.is_file() {
                fs::copy(&bootstrap_src, &exe_dst).expect("copy bootstrap.exe -> BrexzenSearch.exe");
                if ico_path.is_file() {
                    embed_ico_into_exe(&exe_dst, &ico_path);
                }
            }
            copy_if_needed(&app_manifest, &target_dir.join("BrexzenSearch.exe.manifest"));
            for file in [
                "chrome_100_percent.pak",
                "chrome_200_percent.pak",
                "chrome_elf.dll",
                "d3dcompiler_47.dll",
                "dxcompiler.dll",
                "icudtl.dat",
                "libcef.dll",
                "resources.pak",
                "v8_context_snapshot.bin",
                "vk_swiftshader.dll",
                "vk_swiftshader_icd.json",
                "vulkan-1.dll",
            ] {
                copy_if_needed(&cef_dir.join(file), &target_dir.join(file));
            }
            let locale_list = env::var("BREX_CEF_LOCALES").unwrap_or_else(|_| "en-US.pak".to_string());
            let dst_locales = target_dir.join("locales");
            let _ = fs::create_dir_all(&dst_locales);
            for loc in locale_list.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                copy_if_needed(&cef_dir.join("locales").join(loc), &dst_locales.join(loc));
            }
        }
    }
    }

    // 3. Embed compiled Vite React shell bundle (`frontend/dist`) into OUT_DIR/frontend_assets.rs
    let frontend_dist = repo_root.join("frontend").join("dist");
    println!("cargo::rerun-if-changed={}", frontend_dist.display());
    let mut entries_code = String::new();
    collect_dist_assets(&frontend_dist, &frontend_dist, &mut entries_code);
    let gen_rs = format!(
        "pub fn resolve_frontend_asset(path: &str) -> Option<(&'static [u8], &'static str)> {{\n    match path {{\n{entries_code}        _ => None,\n    }}\n}}\n"
    );
    let _ = fs::write(out_dir.join("frontend_assets.rs"), gen_rs);
}

#[cfg(windows)]
fn embed_ico_into_exe(exe_path: &Path, ico_path: &Path) {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;

    type HANDLE = *mut core::ffi::c_void;
    type BOOL = i32;

    #[link(name = "kernel32")]
    extern "system" {
        fn BeginUpdateResourceW(pFileName: *const u16, bDeleteExistingResources: BOOL) -> HANDLE;
        fn UpdateResourceW(
            hUpdate: HANDLE,
            lpType: *const u16,
            lpName: *const u16,
            wLanguage: u16,
            lpData: *const u8,
            cb: u32,
        ) -> BOOL;
        fn EndUpdateResourceW(hUpdate: HANDLE, fDiscard: BOOL) -> BOOL;
    }

    const RT_ICON: *const u16 = 3usize as *const u16;
    const RT_GROUP_ICON: *const u16 = 14usize as *const u16;
    const ID_APP_GROUP: *const u16 = 1usize as *const u16;
    const ID_GENERIC_CEF: *const u16 = 32512usize as *const u16;
    const LANG_EN_US: u16 = 0x0409;

    let ico = fs::read(ico_path).expect("read Search.ico");
    assert!(ico.len() >= 6, "invalid ICO header");
    let id_type = u16::from_le_bytes([ico[2], ico[3]]);
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    assert!(id_type == 1 && count > 0, "expected valid ICO resource");
    assert!(ico.len() >= 6 + count * 16, "truncated ICO directory");

    let mut wide: Vec<u16> = OsStr::new(exe_path).encode_wide().collect();
    wide.push(0);

    unsafe {
        let h = BeginUpdateResourceW(wide.as_ptr(), 0);
        assert!(!h.is_null(), "BeginUpdateResourceW failed for {}", exe_path.display());

        // Remove CEF bootstrap's generic #32512 icon group and any leftover RT_ICON slots
        let _ = UpdateResourceW(h, RT_GROUP_ICON, ID_GENERIC_CEF, LANG_EN_US, ptr::null(), 0);
        if count < 8 {
            for extra in (count + 1)..=8 {
                let _ = UpdateResourceW(h, RT_ICON, extra as *const u16, LANG_EN_US, ptr::null(), 0);
            }
        }

        let mut grp = Vec::with_capacity(6 + count * 14);
        grp.extend_from_slice(&ico[0..6]);

        for i in 0..count {
            let off = 6 + i * 16;
            let entry = &ico[off..off + 16];
            let bytes_in_res = u32::from_le_bytes([entry[8], entry[9], entry[10], entry[11]]) as usize;
            let img_offset = u32::from_le_bytes([entry[12], entry[13], entry[14], entry[15]]) as usize;
            assert!(img_offset + bytes_in_res <= ico.len(), "truncated ICO frame {i}");
            let frame = &ico[img_offset..img_offset + bytes_in_res];
            let icon_id = (i + 1) as u16;
            let ok = UpdateResourceW(
                h,
                RT_ICON,
                icon_id as usize as *const u16,
                LANG_EN_US,
                frame.as_ptr(),
                frame.len() as u32,
            );
            assert!(ok != 0, "UpdateResourceW failed for RT_ICON #{icon_id}");

            grp.extend_from_slice(&entry[0..12]);
            grp.extend_from_slice(&icon_id.to_le_bytes());
        }

        let ok = UpdateResourceW(
            h,
            RT_GROUP_ICON,
            ID_APP_GROUP,
            LANG_EN_US,
            grp.as_ptr(),
            grp.len() as u32,
        );
        assert!(ok != 0, "UpdateResourceW failed for RT_GROUP_ICON #1");

        let ok = EndUpdateResourceW(h, 0);
        assert!(ok != 0, "EndUpdateResourceW failed for {}", exe_path.display());
    }
}

#[cfg(not(windows))]
fn embed_ico_into_exe(_exe_path: &Path, _ico_path: &Path) {}

fn collect_dist_assets(base: &Path, dir: &Path, out: &mut String) {
    let Ok(read) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = read.flatten().map(|e| e.path()).collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            collect_dist_assets(base, &p, out);
        } else if p.is_file() {
            println!("cargo::rerun-if-changed={}", p.display());
            if let Ok(rel) = p.strip_prefix(base) {
                let url_path = format!("/{}", rel.to_string_lossy().replace('\\', "/"));
                let mime = match p.extension().and_then(|e| e.to_str()).unwrap_or("") {
                    "html" => "text/html",
                    "js" | "mjs" => "application/javascript",
                    "css" => "text/css",
                    "svg" => "image/svg+xml",
                    "png" => "image/png",
                    "json" => "application/json",
                    "woff2" => "font/woff2",
                    _ => "application/octet-stream",
                };
                let abs = p.to_string_lossy().replace('\\', "\\\\");
                out.push_str(&format!(
                    "        {url_path:?} => Some((include_bytes!(\"{abs}\"), {mime:?})),\n"
                ));
            }
        }
    }
}
