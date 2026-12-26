slint::include_modules!();

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lan_drop_core::settings::hex_random_public;
use lan_drop_core::state::AppState;
use lan_drop_core::transfer::{
    send_transfer_request, start_file_send_local, start_text_send, RequestMeta,
};
use lan_drop_core::{platform, print_banner, start_server};
use serde_json::Value;
use slint::{Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel, Weak};

struct Snap {
    devices: Vec<Device>,
    pending: Vec<PendingItem>,
    active: Vec<ActiveItem>,
    texts: Vec<TextItem>,
}

fn field(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or("").to_string()
}

fn num(v: &Value, key: &str) -> u64 {
    v.get(key)
        .and_then(|x| x.as_u64().or_else(|| x.as_f64().map(|f| f.max(0.0) as u64)))
        .unwrap_or(0)
}

fn human(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut idx = 0;
    while value >= 1024.0 && idx < UNITS.len() - 1 {
        value /= 1024.0;
        idx += 1;
    }
    if idx == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[idx])
    }
}

fn copy_clipboard(text: &str) -> Result<(), String> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let tools: [(&str, &[&str]); 3] = [
        ("xclip", &["-selection", "clipboard"]),
        ("xsel", &["--clipboard", "--input"]),
        ("wl-copy", &[]),
    ];
    for (cmd, args) in tools {
        let Ok(mut child) = Command::new(cmd)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            continue;
        };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(text.as_bytes());
        }
        if child.wait().map(|s| s.success()).unwrap_or(false) {
            return Ok(());
        }
    }
    Err("Tidak ada alat clipboard (xclip/xsel/wl-copy).".to_string())
}

fn clear_toast_later(weak: Weak<AppWindow>, sent: SharedString) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(3500));
        let _ = weak.upgrade_in_event_loop(move |ui| {
            if ui.get_toast() == sent {
                ui.set_toast(SharedString::new());
            }
        });
    });
}

fn toast_ui(ui: &AppWindow, message: impl Into<String>) {
    let message = SharedString::from(message.into());
    ui.set_toast(message.clone());
    clear_toast_later(ui.as_weak(), message);
}

fn toast(weak: &Weak<AppWindow>, message: impl Into<String>) {
    let message = SharedString::from(message.into());
    let shown = message.clone();
    let w = weak.clone();
    let _ = weak.upgrade_in_event_loop(move |ui| ui.set_toast(shown));
    clear_toast_later(w, message);
}

fn ago(now: u128, ts: u128) -> String {
    let mins = now.saturating_sub(ts) / 60_000;
    if mins < 1 {
        "baru saja".to_string()
    } else if mins < 60 {
        format!("{mins} mnt lalu")
    } else if mins < 60 * 24 {
        format!("{} jam lalu", mins / 60)
    } else {
        format!("{} hari lalu", mins / (60 * 24))
    }
}

fn status_label(status: &str) -> &'static str {
    match status {
        "completed" => "Selesai",
        "failed" => "Gagal",
        "cancelled" => "Dibatalkan",
        "rejected" => "Ditolak",
        "unconfirmed" => "Belum pasti",
        _ => "Diproses",
    }
}

fn active_label(status: &str) -> &'static str {
    match status {
        "transferring" => "Mentransfer",
        "pending" => "Menunggu jawaban",
        "accepted" => "Menyiapkan",
        _ => "Diproses",
    }
}

fn build_history(state: &Arc<AppState>) -> Vec<HistoryItem> {
    let now = lan_drop_core::state::now_ms();
    state
        .history
        .list()
        .into_iter()
        .map(|e| {
            let direction = field(&e, "direction");
            let arrow = if direction == "receive" { "←" } else { "→" };
            let status = field(&e, "status");
            let reason = field(&e, "reason");
            let detail = if reason.is_empty() {
                status_label(&status).to_string()
            } else {
                format!("{}: {reason}", status_label(&status))
            };
            let saved = e.get("savedTo").and_then(Value::as_str).unwrap_or("");
            let is_text = field(&e, "fileName") == "Teks" && saved.is_empty();
            let can_open = direction == "receive"
                && status == "completed"
                && !saved.is_empty()
                && std::path::Path::new(saved).exists();
            let meta = if is_text {
                format!(
                    "{arrow} {}  ·  {}",
                    field(&e, "peer"),
                    ago(now, num(&e, "ts") as u128)
                )
            } else {
                format!(
                    "{arrow} {}  ·  {}  ·  {}",
                    field(&e, "peer"),
                    human(num(&e, "fileSize")),
                    ago(now, num(&e, "ts") as u128)
                )
            };
            HistoryItem {
                hid: field(&e, "id").into(),
                title: field(&e, "fileName").into(),
                detail: detail.into(),
                meta: meta.into(),
                status: status.into(),
                can_open,
                path: saved.into(),
                is_text,
            }
        })
        .collect()
}

#[derive(Clone)]
struct RawThumb {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl RawThumb {
    fn to_image(&self) -> Image {
        let mut buffer = SharedPixelBuffer::<Rgba8Pixel>::new(self.width, self.height);
        buffer.make_mut_bytes().copy_from_slice(&self.rgba);
        Image::from_rgba8(buffer)
    }
}

struct GalleryData {
    gid: String,
    title: String,
    meta: String,
    thumb: Arc<RawThumb>,
}

fn decode_thumb(bytes: &[u8]) -> Option<RawThumb> {
    let img = image::load_from_memory(bytes).ok()?;
    let thumb = img.thumbnail(240, 180);
    let rgba = thumb.to_rgba8();
    let (width, height) = (rgba.width(), rgba.height());
    if width == 0 || height == 0 {
        return None;
    }
    Some(RawThumb {
        width,
        height,
        rgba: rgba.into_raw(),
    })
}

async fn build_gallery(
    state: &Arc<AppState>,
    cache: &mut HashMap<String, Arc<RawThumb>>,
    failed: &mut HashSet<String>,
) -> Vec<GalleryData> {
    let now = lan_drop_core::state::now_ms();
    let mut out = Vec::new();
    for e in state.history.list() {
        if out.len() >= 24 {
            break;
        }
        if field(&e, "status") != "completed" {
            continue;
        }
        let Some(tid) = e.get("thumbnailId").and_then(Value::as_str) else {
            continue;
        };
        if tid.is_empty() {
            continue;
        }
        let tid = tid.to_string();
        let img = if let Some(img) = cache.get(&tid) {
            Some(img.clone())
        } else if failed.contains(&tid) {
            None
        } else {
            match state.thumbnails.get(&tid).await {
                Some((bytes, _)) => {
                    let decoded = tokio::task::spawn_blocking(move || decode_thumb(&bytes))
                        .await
                        .ok()
                        .flatten();
                    match decoded {
                        Some(img) => {
                            let img = Arc::new(img);
                            cache.insert(tid.clone(), img.clone());
                            Some(img)
                        }
                        None => {
                            failed.insert(tid.clone());
                            None
                        }
                    }
                }
                None => {
                    failed.insert(tid.clone());
                    None
                }
            }
        };
        let Some(thumb) = img else {
            continue;
        };
        let direction = field(&e, "direction");
        let arrow = if direction == "receive" { "←" } else { "→" };
        let meta = format!(
            "{arrow} {}  ·  {}  ·  {}",
            field(&e, "peer"),
            human(num(&e, "fileSize")),
            ago(now, num(&e, "ts") as u128)
        );
        out.push(GalleryData {
            gid: field(&e, "id"),
            title: field(&e, "fileName"),
            meta,
            thumb,
        });
    }
    out
}

fn build_qr(text: &str) -> Option<Image> {
    let code = qrcode::QrCode::new(text.as_bytes()).ok()?;
    let n = code.width();
    let modules = code.to_colors();
    if n == 0 || modules.len() != n * n {
        return None;
    }
    let quiet = 4usize;
    let total = n + quiet * 2;
    let cell = (240 / total).max(2);
    let size = (total * cell) as u32;
    let mut buffer = SharedPixelBuffer::<Rgba8Pixel>::new(size, size);
    buffer.make_mut_bytes().fill(255);
    {
        let bytes = buffer.make_mut_bytes();
        let stride = size as usize;
        for y in 0..n {
            for x in 0..n {
                if modules[y * n + x] != qrcode::Color::Dark {
                    continue;
                }
                for dy in 0..cell {
                    for dx in 0..cell {
                        let px = (quiet + x) * cell + dx;
                        let py = (quiet + y) * cell + dy;
                        let idx = (py * stride + px) * 4;
                        bytes[idx] = 0;
                        bytes[idx + 1] = 0;
                        bytes[idx + 2] = 0;
                    }
                }
            }
        }
    }
    Some(Image::from_rgba8(buffer))
}

fn build_urls(state: &Arc<AppState>, port: u16) -> Vec<UrlItem> {
    let key = state.access_key();
    let mut urls: Vec<UrlItem> = platform::lan_interfaces()
        .into_iter()
        .map(|(name, ip, _)| UrlItem {
            label: format!("LAN · {name}").into(),
            url: format!("http://{ip}:{port}/?k={key}").into(),
        })
        .collect();
    if let Some(ts) = platform::own_addresses()
        .into_iter()
        .find(|a| platform::is_tailscale_ipv4(a))
    {
        urls.push(UrlItem {
            label: "Tailscale".into(),
            url: format!("http://{ts}:{port}/?k={key}").into(),
        });
    }
    if urls.is_empty() {
        urls.push(UrlItem {
            label: "Lokal".into(),
            url: format!("http://127.0.0.1:{port}/?k={key}").into(),
        });
    }
    urls
}

fn gather(state: &Arc<AppState>) -> Snap {
    let now = lan_drop_core::state::now_ms();

    let devices = state
        .discovery
        .devices(None)
        .iter()
        .map(|d| {
            let via = field(d, "via");
            let ip = field(d, "ip");
            let tport = num(d, "transferPort");
            let fallback = d.get("fallback").and_then(Value::as_bool).unwrap_or(false);
            let meta = format!(
                "{ip}  ·  port transfer {tport}  ·  {via}{}",
                if fallback { " (cadangan)" } else { "" }
            );
            Device {
                name: field(d, "deviceName").into(),
                ip: ip.into(),
                port: tport as i32,
                meta: meta.into(),
            }
        })
        .collect();

    let mut pending = Vec::new();
    for p in state.transfers.pending_list() {
        if field(&p, "status") != "pending" {
            continue;
        }
        let kind = field(&p, "kind");
        let sender = field(&p, "senderName");
        let title = if kind == "text" {
            "Teks masuk".to_string()
        } else {
            field(&p, "fileName")
        };
        let detail = if kind == "text" {
            format!("dari {sender}")
        } else {
            format!("dari {sender}  ·  {}", human(num(&p, "fileSize")))
        };
        pending.push(PendingItem {
            rid: field(&p, "requestId").into(),
            title: title.into(),
            detail: detail.into(),
        });
    }

    let mut active = Vec::new();
    for a in state.transfers.active_list() {
        let direction = field(&a, "direction");
        let status = field(&a, "status");
        if direction == "receive" && status == "pending" {
            continue;
        }
        let raw_name = field(&a, "fileName");
        let title = if raw_name == "Teks" || raw_name.is_empty() {
            "Teks".to_string()
        } else {
            raw_name
        };
        let peer = field(&a, "peer");
        let peer = if direction == "send" {
            format!("→ {peer}")
        } else {
            format!("← {peer}")
        };
        let percent = num(&a, "percent").min(100) as i32;
        let detail = format!(
            "{}  ·  {}",
            active_label(&status),
            human(num(&a, "fileSize"))
        );
        active.push(ActiveItem {
            rid: field(&a, "requestId").into(),
            role: direction.into(),
            title: title.into(),
            peer: peer.into(),
            percent,
            detail: detail.into(),
        });
    }

    let texts: Vec<TextItem> = state
        .transfers
        .texts_list()
        .iter()
        .rev()
        .map(|t| {
            let ts = num(t, "timestamp") as u128;
            let mins = now.saturating_sub(ts) / 60_000;
            let time = if mins < 1 {
                "baru saja".to_string()
            } else if mins < 60 {
                format!("{mins} mnt lalu")
            } else {
                format!("{} jam lalu", mins / 60)
            };
            TextItem {
                tid: field(t, "id").into(),
                sender: field(t, "senderName").into(),
                body: field(t, "text").into(),
                time: time.into(),
            }
        })
        .collect();

    Snap {
        devices,
        pending,
        active,
        texts,
    }
}

async fn wait_decision(state: &Arc<AppState>, weak: &Weak<AppWindow>, id: &str) -> bool {
    for _ in 0..400 {
        let Some(status) = state.transfers.status_json(id) else {
            toast(weak, "Permintaan hilang dari server.");
            return false;
        };
        match field(&status, "status").as_str() {
            "accepted" => return true,
            "rejected" => {
                let reason = field(&status, "reason");
                toast(
                    weak,
                    format!(
                        "Ditolak oleh perangkat tujuan{}.",
                        if reason.is_empty() {
                            String::new()
                        } else {
                            format!(": {reason}")
                        }
                    ),
                );
                return false;
            }
            "disconnected" | "cancelled" | "failed" => {
                let reason = field(&status, "reason");
                toast(
                    weak,
                    if reason.is_empty() {
                        "Permintaan gagal atau koneksi putus.".to_string()
                    } else {
                        format!("Gagal: {reason}")
                    },
                );
                return false;
            }
            _ => {}
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    toast(weak, "Tidak ada jawaban dari perangkat tujuan.");
    false
}

async fn send_file(
    state: Arc<AppState>,
    weak: Weak<AppWindow>,
    ip: String,
    port: u16,
    name: String,
    path: String,
) {
    let file_name = std::path::Path::new(&path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file")
        .to_string();
    let file_size = match std::fs::metadata(&path) {
        Ok(m) => m.len(),
        Err(err) => {
            toast(&weak, format!("File tidak bisa dibaca: {err}"));
            return;
        }
    };
    let meta = RequestMeta {
        target_ip: ip,
        target_port: port,
        file_name: file_name.clone(),
        file_size,
        resume_id: Some(hex_random_public(16)),
        batch_id: None,
        peer_name: Some(name),
        sender_name: state.device_name.clone(),
        sender_id: state.settings.device_id(),
        kind: "file".to_string(),
    };
    let id = match send_transfer_request(state.clone(), meta).await {
        Ok(id) => id,
        Err(err) => {
            toast(&weak, format!("Gagal meminta kirim: {err}"));
            return;
        }
    };
    if !wait_decision(&state, &weak, &id).await {
        return;
    }
    toast(&weak, format!("Mengirim {file_name}…"));
    match start_file_send_local(state.clone(), &id, &path).await {
        Ok(_) => toast(&weak, format!("Terkirim: {file_name}")),
        Err(err) => toast(&weak, format!("Gagal mengirim {file_name}: {err}")),
    }
}

async fn send_text(
    state: Arc<AppState>,
    weak: Weak<AppWindow>,
    ip: String,
    port: u16,
    name: String,
    text: String,
) {
    let meta = RequestMeta {
        target_ip: ip,
        target_port: port,
        file_name: "Teks".to_string(),
        file_size: 0,
        resume_id: None,
        batch_id: None,
        peer_name: Some(name),
        sender_name: state.device_name.clone(),
        sender_id: state.settings.device_id(),
        kind: "text".to_string(),
    };
    let id = match send_transfer_request(state.clone(), meta).await {
        Ok(id) => id,
        Err(err) => {
            toast(&weak, format!("Gagal mengirim teks: {err}"));
            return;
        }
    };
    if !wait_decision(&state, &weak, &id).await {
        return;
    }
    match start_text_send(state.clone(), &id, &text).await {
        Ok(()) => toast(&weak, "Teks terkirim."),
        Err(err) => toast(&weak, format!("Gagal mengirim teks: {err}")),
    }
}

fn parse_port() -> Option<u16> {
    std::env::var("PORT")
        .ok()
        .and_then(|v| v.trim().parse::<u16>().ok())
        .filter(|p| *p > 0)
}

fn main() {
    let headless = std::env::args().any(|a| a == "--core" || a == "--headless")
        || std::env::var("LANDROP_HEADLESS").as_deref() == Ok("1");

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("runtime");
    if headless {
        runtime.block_on(lan_drop_core::run_cli());
        return;
    }

    let handle = match runtime.block_on(start_server(parse_port())) {
        Ok(handle) => handle,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(1);
        }
    };
    print_banner(&handle);
    let http_port = handle.http_port;
    let state = handle.state.clone();
    let rt = runtime.handle().clone();

    let ui = AppWindow::new().expect("window");
    ui.set_device_name(SharedString::from(state.device_name.clone()));
    let lan_ip = platform::lan_interfaces()
        .into_iter()
        .next()
        .map(|(_, ip, _)| ip)
        .unwrap_or_else(|| "127.0.0.1".to_string());
    ui.set_server_info(SharedString::from(format!(
        "http://localhost:{http_port}  ·  http://{lan_ip}:{http_port}"
    )));

    let urls = build_urls(&state, http_port);
    let first_url = urls.first().map(|u| u.url.to_string()).unwrap_or_default();
    ui.set_urls(ModelRc::new(VecModel::from(urls)));
    if !first_url.is_empty() {
        if let Some(qr) = build_qr(&first_url) {
            ui.set_qr(qr);
        }
        ui.set_selected_url(SharedString::from(first_url.clone()));
        ui.set_connect_url(SharedString::from(first_url));
    }

    let text_queue: Arc<Mutex<VecDeque<(String, String, String)>>> =
        Arc::new(Mutex::new(VecDeque::new()));
    let seen_texts: Arc<Mutex<HashSet<String>>> = Arc::new(Mutex::new(
        state
            .transfers
            .texts_list()
            .iter()
            .map(|t| field(t, "id"))
            .collect(),
    ));

    ui.on_open_browser({
        move || {
            let _ = std::process::Command::new("xdg-open")
                .arg(format!("http://localhost:{http_port}/dashboard"))
                .spawn();
        }
    });

    ui.on_select_url({
        let weak = ui.as_weak();
        move |url| {
            let url = url.to_string();
            let qr = build_qr(&url);
            if let Some(ui) = weak.upgrade() {
                ui.set_connect_url(SharedString::from(url));
                if let Some(qr) = qr {
                    ui.set_qr(qr);
                }
            }
        }
    });

    ui.on_copy_text({
        let weak = ui.as_weak();
        move |text| {
            let text = text.to_string();
            let message = match copy_clipboard(&text) {
                Ok(()) => "Disalin ke clipboard.".to_string(),
                Err(err) => format!("Gagal menyalin: {err}"),
            };
            toast(&weak, message);
        }
    });

    ui.on_reveal({
        let weak = ui.as_weak();
        let state = state.clone();
        move |id| {
            let id = id.to_string();
            let saved = state.history.get(&id).and_then(|entry| {
                entry
                    .get("savedTo")
                    .and_then(Value::as_str)
                    .map(str::to_string)
            });
            let Some(path) = saved else {
                toast(&weak, "File tidak ditemukan di riwayat.");
                return;
            };
            if !std::path::Path::new(&path).exists() {
                toast(&weak, "File sudah tidak ada di disk.");
                return;
            }
            let weak = weak.clone();
            std::thread::spawn(move || {
                if let Err(err) = platform::reveal_in_file_manager(std::path::Path::new(&path)) {
                    toast(&weak, format!("Gagal membuka folder: {err}"));
                }
            });
        }
    });

    ui.on_send_file({
        let weak = ui.as_weak();
        let state = state.clone();
        let rt = rt.clone();
        move |ip, port, name| {
            let ip = ip.to_string();
            let port = port as u16;
            let name = name.to_string();
            let weak = weak.clone();
            let state = state.clone();
            let rt = rt.clone();
            std::thread::spawn(move || {
                let output = std::process::Command::new("zenity")
                    .args(["--file-selection", "--title=Pilih file untuk dikirim"])
                    .output();
                let path = match output {
                    Ok(out) if out.status.success() => {
                        String::from_utf8_lossy(&out.stdout).trim().to_string()
                    }
                    Ok(_) => {
                        toast(&weak, "Pemilih file dibatalkan atau gagal.");
                        return;
                    }
                    Err(err) => {
                        toast(&weak, format!("zenity tidak tersedia: {err}"));
                        return;
                    }
                };
                if path.is_empty() {
                    return;
                }
                rt.spawn(async move {
                    send_file(state, weak, ip, port, name, path).await;
                });
            });
        }
    });

    ui.on_open_text({
        let weak = ui.as_weak();
        move |ip, port, name| {
            if let Some(ui) = weak.upgrade() {
                ui.set_text_target(name);
                ui.set_text_target_ip(ip);
                ui.set_text_target_port(port);
                ui.set_text_draft(SharedString::new());
                ui.set_page(2);
            }
        }
    });

    ui.on_send_text({
        let weak = ui.as_weak();
        let state = state.clone();
        let rt = rt.clone();
        move |draft| {
            let Some(ui) = weak.upgrade() else { return };
            let text = draft.to_string();
            if text.trim().is_empty() {
                toast_ui(&ui, "Teks kosong.");
                return;
            }
            let ip = ui.get_text_target_ip().to_string();
            let port = ui.get_text_target_port() as u16;
            let name = ui.get_text_target().to_string();
            if ip.is_empty() || port == 0 {
                toast_ui(&ui, "Pilih perangkat dulu di halaman Perangkat.");
                return;
            }
            toast_ui(&ui, "Mengirim teks…");
            let weak = weak.clone();
            let state = state.clone();
            rt.spawn(async move {
                send_text(state, weak, ip, port, name, text).await;
            });
        }
    });

    ui.on_accept({
        let weak = ui.as_weak();
        let state = state.clone();
        move |rid| match state.transfers.respond(&state, rid.as_str(), true, None) {
            Ok(_) => {
                if let Some(ui) = weak.upgrade() {
                    toast_ui(&ui, "Diterima — menunggu data…");
                }
            }
            Err(err) => toast(&weak, err),
        }
    });

    ui.on_reject({
        let weak = ui.as_weak();
        let state = state.clone();
        move |rid| {
            if let Err(err) = state.transfers.respond(&state, rid.as_str(), false, None) {
                toast(&weak, err);
            }
        }
    });

    ui.on_cancel({
        let weak = ui.as_weak();
        let state = state.clone();
        move |rid, role| {
            let result = if role.as_str() == "receive" {
                state.transfers.cancel_incoming(rid.as_str())
            } else {
                state.transfers.cancel_outgoing(rid.as_str())
            };
            if let Err(err) = result {
                toast(&weak, err);
            }
        }
    });

    ui.on_ack({
        let state = state.clone();
        move |tid| {
            state.transfers.consume_text(tid.as_str());
        }
    });

    ui.on_close_text_popup({
        let weak = ui.as_weak();
        let state = state.clone();
        let text_queue = text_queue.clone();
        move || {
            let Some(ui) = weak.upgrade() else { return };
            let id = ui.get_text_popup_id().to_string();
            if !id.is_empty() {
                state.transfers.consume_text(id.as_str());
            }
            let next = text_queue.lock().ok().and_then(|mut q| q.pop_front());
            match next {
                Some((id, sender, body)) => {
                    ui.set_text_popup_id(SharedString::from(id));
                    ui.set_text_popup_sender(SharedString::from(sender));
                    ui.set_text_popup_body(SharedString::from(body));
                    ui.set_text_popup(true);
                }
                None => ui.set_text_popup(false),
            }
        }
    });

    let weak = ui.as_weak();
    let poll_state = state.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(450));
        let snap = gather(&poll_state);
        if let Ok(mut seen) = seen_texts.lock() {
            let baru: Vec<(String, String, String)> = snap
                .texts
                .iter()
                .rev()
                .filter(|t| seen.insert(t.tid.to_string()))
                .map(|t| (t.tid.to_string(), t.sender.to_string(), t.body.to_string()))
                .collect();
            if let Ok(mut q) = text_queue.lock() {
                for item in baru {
                    q.push_back(item);
                }
            }
        }
        let tq = text_queue.clone();
        let res = weak.upgrade_in_event_loop(move |ui| {
            ui.set_devices(ModelRc::new(VecModel::from(snap.devices)));
            ui.set_pending(ModelRc::new(VecModel::from(snap.pending)));
            ui.set_active(ModelRc::new(VecModel::from(snap.active)));
            ui.set_texts(ModelRc::new(VecModel::from(snap.texts)));
            if !ui.get_text_popup() {
                let next = tq.lock().ok().and_then(|mut q| q.pop_front());
                if let Some((id, sender, body)) = next {
                    ui.set_text_popup_id(SharedString::from(id));
                    ui.set_text_popup_sender(SharedString::from(sender));
                    ui.set_text_popup_body(SharedString::from(body));
                    ui.set_text_popup(true);
                }
            }
        });
        if res.is_err() {
            break;
        }
    });

    let weak_slow = ui.as_weak();
    let slow_state = state.clone();
    rt.spawn(async move {
        let mut cache: HashMap<String, Arc<RawThumb>> = HashMap::new();
        let mut failed: HashSet<String> = HashSet::new();
        let mut last_hist = String::new();
        let mut last_gal = String::new();
        loop {
            tokio::time::sleep(Duration::from_millis(1500)).await;
            let hist = build_history(&slow_state);
            let hist_sig = hist
                .iter()
                .map(|h| format!("{}:{}:{}:{}", h.hid, h.status, h.can_open, h.meta))
                .collect::<Vec<_>>()
                .join("|");
            let gal = build_gallery(&slow_state, &mut cache, &mut failed).await;
            let gal_sig = gal
                .iter()
                .map(|g| format!("{}:{}", g.gid, g.title))
                .collect::<Vec<_>>()
                .join("|");
            if hist_sig != last_hist || gal_sig != last_gal {
                last_hist = hist_sig;
                last_gal = gal_sig;
                let weak = weak_slow.clone();
                let _ = weak.upgrade_in_event_loop(move |ui| {
                    ui.set_history(ModelRc::new(VecModel::from(hist)));
                    let gallery: Vec<GalleryItem> = gal
                        .into_iter()
                        .map(|g| GalleryItem {
                            gid: g.gid.into(),
                            title: g.title.into(),
                            meta: g.meta.into(),
                            thumb: g.thumb.to_image(),
                        })
                        .collect();
                    ui.set_gallery(ModelRc::new(VecModel::from(gallery)));
                });
            }
        }
    });

    let run_result = ui.run();
    handle.stop();
    runtime.shutdown_timeout(Duration::from_millis(300));
    if let Err(err) = run_result {
        eprintln!("[GUI] berhenti dengan error: {err}");
        std::process::exit(1);
    }
}
