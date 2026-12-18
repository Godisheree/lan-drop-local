//! LAN DROP — jendela native Slint (software renderer, tanpa WebKit).
//!
//! Inti Rust yang sama (`lan_drop_core::start_server`) berjalan in-process;
//! UI membaca state `Arc<AppState>` langsung lewat poll ringan dan memanggil
//! fungsi transfer yang sama dengan HTTP API. `public/` tetap dipakai untuk
//! browser/HP; jendela ini tidak memuat webview sama sekali.

slint::include_modules!();

use std::sync::Arc;
use std::time::Duration;

use lan_drop_core::settings::hex_random_public;
use lan_drop_core::state::AppState;
use lan_drop_core::transfer::{
    send_transfer_request, start_file_send_local, start_text_send, RequestMeta,
};
use lan_drop_core::{platform, print_banner, start_server};
use serde_json::Value;
use slint::{ModelRc, SharedString, VecModel, Weak};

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
    v.get(key).and_then(Value::as_u64).unwrap_or(0)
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

fn toast(weak: &Weak<AppWindow>, message: impl Into<String>) {
    let message = SharedString::from(message.into());
    let _ = weak.upgrade_in_event_loop(move |ui| ui.set_toast(message));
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
        let detail = format!("{status}  ·  {}", human(num(&a, "fileSize")));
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
        "http://localhost:{http_port}\nhttp://{lan_ip}:{http_port}"
    )));

    ui.on_open_browser({
        move || {
            let _ = std::process::Command::new("xdg-open")
                .arg(format!("http://localhost:{http_port}/dashboard"))
                .spawn();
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
                    .args([
                        "--file-selection",
                        "--title=Pilih file untuk dikirim",
                    ])
                    .output();
                let path = match output {
                    Ok(out) if out.status.success() => {
                        String::from_utf8_lossy(&out.stdout).trim().to_string()
                    }
                    _ => return,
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
                ui.set_toast(SharedString::from("Teks kosong."));
                return;
            }
            let ip = ui.get_text_target_ip().to_string();
            let port = ui.get_text_target_port() as u16;
            let name = ui.get_text_target().to_string();
            if ip.is_empty() || port == 0 {
                ui.set_toast(SharedString::from("Pilih perangkat dulu di halaman Perangkat."));
                return;
            }
            ui.set_toast(SharedString::from("Mengirim teks…"));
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
                    ui.set_toast(SharedString::from("Diterima — menunggu data…"));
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

    // Poll ringan: 450 ms. Cukup untuk progres transfer dan daftar perangkat.
    let weak = ui.as_weak();
    let poll_state = state.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(450));
        let snap = gather(&poll_state);
        let res = weak.upgrade_in_event_loop(move |ui| {
            ui.set_devices(ModelRc::new(VecModel::from(snap.devices)));
            ui.set_pending(ModelRc::new(VecModel::from(snap.pending)));
            ui.set_active(ModelRc::new(VecModel::from(snap.active)));
            ui.set_texts(ModelRc::new(VecModel::from(snap.texts)));
        });
        if res.is_err() {
            break;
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
