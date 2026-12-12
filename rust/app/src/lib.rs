//! LAN DROP — Tauri 2 (desktop + Android).
//!
//! Tidak ada Node sama sekali. Server HTTP, discovery UDP dan transfer TCP
//! dijalankan di proses yang sama lewat `lan_drop_core::start_server`, lalu
//! jendela memuat `http://127.0.0.1:<port>` seperti browser biasa. Jadi
//! `public/` tetap dipakai apa adanya, tanpa build step frontend, dan tidak ada
//! proses anak yang harus dijaga hidupnya.
//!
//! Jendela didefinisikan di `tauri.conf.json` (`label: main`) karena Android
//! tidak mengizinkan pembuatan jendela dari kode. Desktop hanya menampilkan,
//! menyembunyikan, atau mengarahkan ulang jendela itu.
//!
//! Mode terminal (`--core`/`--headless`) menjalankan `run_cli`, jadi satu
//! binary bisa dipakai di server tanpa GUI.

use std::sync::Mutex;

use lan_drop_core::{print_banner, start_server, ServerHandle};
use tauri::{AppHandle, Manager, RunEvent};

const WINDOW: &str = "main";
/// Port yang ditulis di `tauri.conf.json`; kalau server terpaksa pindah port,
/// jendela diarahkan ulang ke port yang sebenarnya.
const CONFIG_PORT: u16 = 3000;

/// Server yang hidup selama aplikasi berjalan. Disimpan di state supaya bisa
/// dimatikan rapi saat keluar, bukan ikut mati bersama proses tanpa penutupan
/// listener.
struct CoreState {
    handle: Mutex<Option<ServerHandle>>,
    /// Dibaca menu tray (desktop). Di Android port datang dari konfigurasi.
    #[cfg_attr(mobile, allow(dead_code))]
    port: u16,
}

fn parse_port() -> Option<u16> {
    std::env::var("PORT")
        .ok()
        .and_then(|v| v.trim().parse::<u16>().ok())
        .filter(|p| *p > 0)
}

#[cfg_attr(mobile, allow(dead_code))]
fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(WINDOW) {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Arahkan jendela ke port yang benar-benar dipakai server. Kalau port sesuai
/// konfigurasi, tidak ada navigasi ulang — halaman tidak berkedip.
#[cfg_attr(mobile, allow(dead_code))]
fn point_window(app: &AppHandle, port: u16) {
    if port == CONFIG_PORT {
        return;
    }
    if let Some(window) = app.get_webview_window(WINDOW) {
        if let Ok(url) = format!("http://127.0.0.1:{port}/?nosw=1").parse::<tauri::Url>() {
            let _ = window.navigate(url);
        }
    }
}

#[cfg(desktop)]
mod desktop {
    use super::{show_window, CoreState, WINDOW};
    use lan_drop_core::platform;
    use tauri::menu::{Menu, MenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    use tauri::{AppHandle, Manager};
    use tauri_plugin_clipboard_manager::ClipboardExt;

    /// URL dashboard yang bisa dibuka perangkat lain — dipakai menu tray
    /// "Salin alamat dashboard".
    fn dashboard_url(port: u16) -> String {
        let lan = platform::lan_interfaces()
            .into_iter()
            .next()
            .map(|(_, ip, _)| ip);
        match lan {
            Some(ip) => format!("http://{ip}:{port}/dashboard"),
            None => format!("http://localhost:{port}/dashboard"),
        }
    }

    fn open_in_browser(url: &str) -> Result<(), String> {
        let opener = if cfg!(target_os = "windows") {
            ("rundll32", vec!["url.dll,FileProtocolHandler", url])
        } else if cfg!(target_os = "macos") {
            ("open", vec![url])
        } else {
            ("xdg-open", vec![url])
        };
        std::process::Command::new(opener.0)
            .args(opener.1)
            .spawn()
            .map(|_| ())
            .map_err(|err| err.to_string())
    }

    pub fn build_tray(app: &AppHandle) -> tauri::Result<()> {
        let open = MenuItem::with_id(app, "open", "Buka LAN DROP", true, None::<&str>)?;
        let browser = MenuItem::with_id(
            app,
            "browser",
            "Buka dashboard di browser",
            true,
            None::<&str>,
        )?;
        let copy = MenuItem::with_id(app, "copy", "Salin alamat dashboard", true, None::<&str>)?;
        let quit = MenuItem::with_id(app, "quit", "Keluar", true, None::<&str>)?;
        let menu = Menu::with_items(app, &[&open, &browser, &copy, &quit])?;

        let mut builder = TrayIconBuilder::with_id("lan-drop")
            .tooltip("LAN DROP — jalan di background")
            .menu(&menu)
            .show_menu_on_left_click(false)
            .on_menu_event(|app, event| {
                let port = app.state::<CoreState>().port;
                match event.id().as_ref() {
                    "open" => show_window(app),
                    "browser" => {
                        let _ = open_in_browser(&format!("http://localhost:{port}/dashboard"));
                    }
                    "copy" => {
                        let _ = app.clipboard().write_text(dashboard_url(port));
                    }
                    "quit" => app.exit(0),
                    _ => {}
                }
            })
            .on_tray_icon_event(|tray, event| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = event
                {
                    show_window(tray.app_handle());
                }
            });

        // Ikon yang sama dengan PWA: satu aset, tidak ada gambar kedua yang
        // harus ikut dirawat.
        if let Some(icon) = app.default_window_icon().cloned() {
            builder = builder.icon(icon);
        }
        builder.build(app)?;
        Ok(())
    }

    /// Desktop: mulai tanpa jendela kalau `LANDROP_TRAY=1`, selain itu
    /// tampilkan jendela dari konfigurasi.
    pub fn arrange_window(app: &AppHandle) {
        if std::env::var("LANDROP_TRAY").as_deref() == Ok("1") {
            if let Some(window) = app.get_webview_window(WINDOW) {
                let _ = window.hide();
            }
        } else {
            show_window(app);
        }
    }

    pub fn init_plugins(builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
        builder.plugin(tauri_plugin_clipboard_manager::init())
    }
}

#[cfg(mobile)]
/// Android/iOS tidak punya `~` atau `/tmp` (di emulator `/tmp` bahkan tidak
/// ada). Dua env ini menunjuk folder yang benar-benar bisa ditulis aplikasi,
/// sebelum inti memilih lokasi simpan sendiri.
fn prepare_mobile_dirs(app: &AppHandle) {
    use std::path::PathBuf;

    let data = match app.path().app_data_dir() {
        Ok(dir) => dir,
        Err(err) => {
            eprintln!("[Dirs] app_data_dir tidak tersedia: {err}");
            return;
        }
    };
    if let Err(err) = std::fs::create_dir_all(&data) {
        eprintln!("[Dirs] folder data tidak bisa dibuat: {err}");
        return;
    }
    std::env::set_var("LANDROP_DATA_DIR", &data);

    // Path asli dari Android (getExternalFilesDir) ditulis MainActivity ke
    // files/landrop-save-dir. Path karangan sendiri tidak bisa dipakai: sejak
    // Android 10 aplikasi tidak boleh membuat Android/data/<paket> sendiri.
    let marker = data.join("files").join("landrop-save-dir");
    let from_android = std::fs::read_to_string(&marker)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty());

    let save = match from_android {
        Some(dir) => PathBuf::from(dir),
        None => {
            let external = std::env::var("EXTERNAL_STORAGE")
                .ok()
                .filter(|v| !v.trim().is_empty())
                .unwrap_or_else(|| "/storage/emulated/0".to_string());
            let package = app.config().identifier.clone();
            let external_save = PathBuf::from(&external)
                .join("Android/data")
                .join(&package)
                .join("files/Download");
            if std::fs::create_dir_all(&external_save).is_ok() {
                external_save
            } else {
                data.join("Download")
            }
        }
    };
    let _ = std::fs::create_dir_all(&save);
    std::env::set_var("LANDROP_SAVE_DIR", &save);
    eprintln!("[Dirs] data={} simpan={}", data.display(), save.display());
}

/// Kirim satu berkas hasil terima ke koleksi media Android.
///
/// `None` = biarkan di folder aplikasi (bukan media, atau pemindahan gagal).
#[cfg(target_os = "android")]
fn publish_to_gallery(
    app: &tauri::AppHandle,
    path: &std::path::Path,
) -> Option<std::path::PathBuf> {
    use tauri::Manager;
    use tauri_plugin_gallery::{Gallery, PublishRequest};

    let name = path.file_name()?.to_string_lossy().to_string();
    let (collection, dir, mime) = gallery_target(&name)?;
    let gallery = app.try_state::<Gallery<tauri::Wry>>()?;
    let request = PublishRequest {
        path: path.to_string_lossy().to_string(),
        name,
        mime: mime.to_string(),
        collection: collection.to_string(),
        relative_dir: dir.to_string(),
    };
    match gallery.publish(request) {
        Ok(result) => Some(std::path::PathBuf::from(result.location)),
        Err(err) => {
            // Berkas tetap di folder simpan: transfer tidak boleh hilang
            // gara-gara galeri menolak.
            eprintln!("[Galeri] gagal memindahkan {path:?}: {err}");
            None
        }
    }
}

/// Ekstensi → (koleksi MediaStore, folder tujuan, MIME).
///
/// Hanya jenis yang memang hidup di galeri/pemutar musik. Arsip, APK, dan
/// dokumen sengaja tidak dipindah: MediaStore tidak mengindeksnya sebagai
/// media, dan memaksakannya justru menyembunyikan berkas dari file manager.
#[cfg(target_os = "android")]
fn gallery_target(name: &str) -> Option<(&'static str, &'static str, &'static str)> {
    let ext = std::path::Path::new(name)
        .extension()
        .and_then(|e| e.to_str())?
        .to_ascii_lowercase();
    let target = match ext.as_str() {
        "jpg" | "jpeg" => ("images", "Pictures/LAN DROP", "image/jpeg"),
        "png" => ("images", "Pictures/LAN DROP", "image/png"),
        "gif" => ("images", "Pictures/LAN DROP", "image/gif"),
        "webp" => ("images", "Pictures/LAN DROP", "image/webp"),
        "bmp" => ("images", "Pictures/LAN DROP", "image/bmp"),
        "heic" => ("images", "Pictures/LAN DROP", "image/heic"),
        "mp4" => ("video", "Movies/LAN DROP", "video/mp4"),
        "m4v" => ("video", "Movies/LAN DROP", "video/mp4"),
        "mkv" => ("video", "Movies/LAN DROP", "video/x-matroska"),
        "mov" => ("video", "Movies/LAN DROP", "video/quicktime"),
        "webm" => ("video", "Movies/LAN DROP", "video/webm"),
        "avi" => ("video", "Movies/LAN DROP", "video/x-msvideo"),
        "3gp" => ("video", "Movies/LAN DROP", "video/3gpp"),
        "mpeg" | "mpg" => ("video", "Movies/LAN DROP", "video/mpeg"),
        "mp3" => ("audio", "Music/LAN DROP", "audio/mpeg"),
        "m4a" => ("audio", "Music/LAN DROP", "audio/mp4"),
        "aac" => ("audio", "Music/LAN DROP", "audio/aac"),
        "wav" => ("audio", "Music/LAN DROP", "audio/wav"),
        "flac" => ("audio", "Music/LAN DROP", "audio/flac"),
        "ogg" => ("audio", "Music/LAN DROP", "audio/ogg"),
        "opus" => ("audio", "Music/LAN DROP", "audio/opus"),
        _ => return None,
    };
    Some(target)
}

/// Titik masuk aplikasi. Di Android fungsi ini yang dipanggil
/// `tauri::mobile_entry_point`; di desktop dipanggil `main.rs`.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Mode tanpa jendela: dipakai di server/headless dan saat `--core`
    // diminta. Tidak perlu memasang webview untuk sekadar melayani transfer.
    // Di Android argumen bukan milik kita, jadi jalur ini hanya untuk desktop.
    #[cfg(desktop)]
    {
        let headless = std::env::args().any(|a| a == "--core")
            || std::env::args().any(|a| a == "--headless")
            || std::env::var("LANDROP_HEADLESS").as_deref() == Ok("1");
        if headless {
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("runtime");
            runtime.block_on(lan_drop_core::run_cli());
            return;
        }
    }

    #[allow(unused_mut)]
    let mut builder = tauri::Builder::default().plugin(tauri_plugin_gallery::init());
    #[cfg(desktop)]
    {
        builder = desktop::init_plugins(builder);
    }

    let app = builder
        .setup(|app| {
            let handle = app.handle().clone();
            // Android/iOS: tentukan folder data & simpan sebelum inti memilih.
            #[cfg(mobile)]
            prepare_mobile_dirs(&handle);
            let port_request = parse_port();
            // Server dinyalakan di runtime async milik Tauri; `block_on` di
            // sini aman karena setup berjalan sebelum event loop.
            let server = tauri::async_runtime::block_on(start_server(port_request))
                .map_err(|message| -> Box<dyn std::error::Error> { message.into() })?;
            let port = server.http_port;
            print_banner(&server);
            app.manage(CoreState {
                handle: Mutex::new(Some(server)),
                port,
            });
            point_window(&handle, port);

            // Android: berkas media yang selesai diterima dipindah ke Galeri.
            // Folder `Android/data` tidak pernah diindeks sistem, jadi tanpa
            // langkah ini foto/video hanya terlihat lewat aplikasi ini.
            #[cfg(target_os = "android")]
            {
                let hook_app = handle.clone();
                lan_drop_core::media::set_after_save(Box::new(move |path| {
                    publish_to_gallery(&hook_app, path)
                }));
            }

            #[cfg(desktop)]
            {
                if let Err(err) = desktop::build_tray(&handle) {
                    // Tray butuh appindicator di Linux (libayatana-appindicator3).
                    // Tanpa itu jangan matikan aplikasi: jendela tetap berguna.
                    eprintln!("[Tray] tidak tersedia: {err}");
                }
                desktop::arrange_window(&handle);
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("gagal membangun aplikasi");

    app.run(|app, event| {
        if let RunEvent::Exit = event {
            if let Some(state) = app.try_state::<CoreState>() {
                if let Ok(mut guard) = state.handle.lock() {
                    if let Some(server) = guard.take() {
                        server.stop();
                    }
                }
            }
        }
    });
}
