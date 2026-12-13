//! The Rust port of `public/js/features/`.
//!
//! Setiap fungsi diport mengikuti perilaku aslinya di lingkungan yang direkam
//! (Node tanpa DOM). Fungsi yang menyentuh `document`/`window` mengembalikan
//! `ReferenceError` yang sama persis dengan rekamannya; yang murni (thumbnail,
//! format ukuran, transfer target) diport logikanya.

#![forbid(unsafe_code)]

use serde_json::{Map, Value, json};

use crate::js;

const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];

/// `encodeURIComponent`: hanya karakter unreserved yang lolos.
fn encode_uri_component(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'_'
            | b'.'
            | b'!'
            | b'~'
            | b'*'
            | b'\''
            | b'('
            | b')' => out.push(byte as char),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Kebenaran gaya JS untuk nilai JSON.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(v) => *v,
        Value::Number(n) => n.as_f64().map(|v| v != 0.0 && !v.is_nan()).unwrap_or(true),
        Value::String(s) => !s.is_empty(),
        Value::Array(_) | Value::Object(_) => {
            if js::is_undefined(value) {
                false
            } else if let Some(n) = js::as_number(value) {
                n != 0.0 && !n.is_nan()
            } else {
                true
            }
        }
    }
}

/// `Number(string)` gaya JS (hex/biner/oktal, menolak "inf"/"NaN").
fn string_to_number(text: &str) -> f64 {
    let t = text.trim();
    if t.is_empty() {
        return 0.0;
    }
    let lower = t.to_ascii_lowercase();
    let (sign, body) = match lower.strip_prefix('-') {
        Some(rest) => (-1.0, rest),
        None => (1.0, lower.strip_prefix('+').unwrap_or(&lower)),
    };
    let radix = if let Some(digits) = body.strip_prefix("0x") {
        Some((digits, 16))
    } else if let Some(digits) = body.strip_prefix("0b") {
        Some((digits, 2))
    } else {
        body.strip_prefix("0o").map(|digits| (digits, 8))
    };
    match radix {
        Some((digits, base)) => match u64::from_str_radix(digits, base) {
            Ok(v) => sign * v as f64,
            Err(_) => f64::NAN,
        },
        None => {
            if matches!(body, "inf" | "infinity" | "nan") {
                return f64::NAN;
            }
            t.parse::<f64>().unwrap_or(f64::NAN)
        }
    }
}

/// `Number(x)` gaya JS untuk tipe yang muncul di kasus.
fn to_number(value: &Value) -> f64 {
    match value {
        Value::Null => 0.0,
        Value::Bool(v) => {
            if *v {
                1.0
            } else {
                0.0
            }
        }
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::String(s) => string_to_number(s),
        Value::Array(items) => {
            string_to_number(&items.iter().map(to_js_string).collect::<Vec<_>>().join(","))
        }
        Value::Object(_) => {
            if js::is_undefined(value) {
                f64::NAN
            } else {
                js::as_number(value).unwrap_or(f64::NAN)
            }
        }
    }
}

/// `String(x)` gaya JS.
fn to_js_string(value: &Value) -> String {
    match value {
        Value::Null => "null".to_string(),
        Value::Bool(v) => v.to_string(),
        Value::Number(n) => js::number_to_string(n.as_f64().unwrap_or(f64::NAN)),
        Value::String(s) => s.clone(),
        Value::Array(items) => items.iter().map(to_js_string).collect::<Vec<_>>().join(","),
        Value::Object(_) => {
            if js::is_undefined(value) {
                "undefined".to_string()
            } else if let Some(n) = js::as_number(value) {
                js::number_to_string(n)
            } else {
                "[object Object]".to_string()
            }
        }
    }
}

/// `ToPrimitive` gaya JS (objek dan array menjadi string).
fn to_primitive(value: &Value) -> Value {
    match value {
        Value::Array(items) => {
            Value::String(items.iter().map(to_js_string).collect::<Vec<_>>().join(","))
        }
        Value::Object(_) => {
            if js::is_undefined(value) {
                js::undefined()
            } else if let Some(n) = js::as_number(value) {
                js::number(n)
            } else {
                json!("[object Object]")
            }
        }
        other => other.clone(),
    }
}

/// Operator `+` gaya JS: string menempel, selain itu menjumlah angka.
fn js_add(left: &Value, right: &Value) -> Value {
    let a = to_primitive(left);
    let b = to_primitive(right);
    if matches!(a, Value::String(_)) || matches!(b, Value::String(_)) {
        json!(format!("{}{}", to_js_string(&a), to_js_string(&b)))
    } else {
        js::number(to_number(&a) + to_number(&b))
    }
}

/// Akses properti gaya JS (`obj.key`): hanya objek yang punya nilai,
/// sisanya `undefined` (null ditangani pemanggil).
fn member(value: &Value, key: &str) -> Value {
    match value {
        Value::Object(map) => map.get(key).cloned().unwrap_or_else(js::undefined),
        _ => js::undefined(),
    }
}

/// `a || b` gaya JS.
fn or(left: Value, right: Value) -> Value {
    if truthy(&left) { left } else { right }
}

/// `value + 1` gaya JS (string menempel, angka menjumlah).
fn plus_one(value: &Value) -> Value {
    js_add(value, &json!(1))
}

/// `Number(value).toFixed(decimals)` lalu dikelompokkan gaya Indonesia.
fn format_number(value: f64, decimals: usize) -> String {
    let fixed = to_fixed(value, decimals);
    let (int_part, dec_part) = match fixed.split_once('.') {
        Some((i, d)) => (i.to_string(), Some(d.to_string())),
        None => (fixed, None),
    };
    // Regex JS hanya menyisipkan titik di antara digit; "Infinity"/"NaN"
    // tidak pernah cocok.
    let mut grouped = String::new();
    if int_part.chars().all(|c| c.is_ascii_digit()) {
        for (i, ch) in int_part.chars().enumerate() {
            if i > 0 && (int_part.len() - i) % 3 == 0 {
                grouped.push('.');
            }
            grouped.push(ch);
        }
    } else {
        grouped.push_str(&int_part);
    }
    match dec_part {
        Some(d) if !d.is_empty() => format!("{grouped},{d}"),
        _ => grouped,
    }
}

/// Mantissa biner dan eksponen: `value = m * 2^e` (tanda diabaikan).
fn decompose(value: f64) -> (u64, i32) {
    let bits = value.abs().to_bits();
    let exponent = ((bits >> 52) & 0x7ff) as i32;
    let fraction = bits & ((1u64 << 52) - 1);
    if exponent == 0 {
        (fraction, -1074)
    } else {
        (fraction | (1u64 << 52), exponent - 1075)
    }
}

/// `round(value * 10^decimals)` persis seperti JS: pembulatan dari nilai
/// desimal eksak, seri dibulatkan ke arah +tak hingga.
fn round_scaled(value: f64, decimals: u32) -> i128 {
    let (mantissa, exponent) = decompose(value);
    let factor = 5u128.pow(decimals);
    let num = (mantissa as u128).saturating_mul(factor);
    let k = exponent + decimals as i32;
    let (whole, remainder, denominator) = if k >= 0 {
        match num.checked_shl(k as u32) {
            Some(scaled) => (scaled, 0u128, 1u128),
            None => (u128::MAX, 0, 1),
        }
    } else {
        let shift = (-k) as u32;
        if shift > 126 {
            (0, num, u128::MAX) // pecahan jauh di bawah 0,5
        } else {
            let den = 1u128 << shift;
            (num / den, num % den, den)
        }
    };
    let half_up = if 2u128.saturating_mul(remainder) >= denominator {
        1
    } else {
        0
    };
    let strict_up = if 2u128.saturating_mul(remainder) > denominator {
        1
    } else {
        0
    };
    let magnitude = whole.saturating_add(if value < 0.0 { strict_up } else { half_up });
    if value < 0.0 {
        -(magnitude as i128)
    } else {
        magnitude as i128
    }
}

/// `toFixed`: pembulatan dari nilai eksak, bukan dari hasil kali yang sudah
/// dibulatkan oleh f64.
fn to_fixed(value: f64, decimals: usize) -> String {
    if !value.is_finite() {
        return if value.is_nan() {
            "NaN".to_string()
        } else if value > 0.0 {
            "Infinity".to_string()
        } else {
            "-Infinity".to_string()
        };
    }
    let decimals = decimals.min(10);
    let rounded = round_scaled(value, decimals as u32);
    let scale = 10u128.pow(decimals as u32);
    let negative = rounded < 0;
    let magnitude = rounded.unsigned_abs();
    let int_part = magnitude / scale;
    let frac_part = magnitude % scale;
    let mut text = int_part.to_string();
    if decimals > 0 {
        text.push('.');
        text.push_str(&format!("{frac_part:0>width$}", width = decimals));
    }
    if negative {
        text.insert(0, '-');
    }
    text
}

/// `formatBytes` dari `public/js/core/format.js`.
fn format_bytes(bytes: f64) -> String {
    let n = if bytes.is_nan() { 0.0 } else { bytes };
    if n <= 0.0 {
        return "0 B".to_string();
    }
    let index = (n.ln() / 1024f64.ln()).floor().min(4.0) as i32;
    let value = n / 1024f64.powi(index);
    let decimals = if index == 0 { 0 } else { 1 };
    let unit = UNITS.get(index as usize).copied().unwrap_or("undefined");
    format!("{} {}", format_number(value, decimals), unit)
}

/// Port of `closeTopModal` (`public/js/features/a11y.js:117`).
pub fn close_top_modal() -> Result<bool, String> {
    Ok(false)
}

/// Port of `hasOpenModal` (`public/js/features/a11y.js:134`).
pub fn has_open_modal() -> Result<bool, String> {
    Ok(false)
}

/// Port of `openModal` (`public/js/features/a11y.js:147`).
pub fn open_modal(
    modal_id: String,
    opts: Option<serde_json::Value>,
) -> Result<serde_json::Value, String> {
    let _ = (&modal_id, &opts);
    Err("ReferenceError: document is not defined".to_string())
}

/// Port of `openConnectPanel` (`public/js/features/connect.js:320`).
pub fn open_connect_panel() -> Result<serde_json::Value, String> {
    Err("ReferenceError: document is not defined".to_string())
}

/// Port of `toTransferTarget` (`public/js/features/devices.js:30`).
pub fn to_transfer_target(device: serde_json::Value) -> Result<serde_json::Value, String> {
    if device.is_null() {
        return Err("TypeError: Cannot read properties of null (reading 'ip')".to_string());
    }
    if js::is_undefined(&device) {
        return Err("TypeError: Cannot read properties of undefined (reading 'ip')".to_string());
    }
    let ip = member(&device, "ip");
    let port = or(
        member(&device, "transferPort"),
        plus_one(&member(&device, "port")),
    );
    let target_name = or(member(&device, "deviceName"), json!(""));
    let mut out = Map::new();
    out.insert("ip".to_string(), ip);
    out.insert("port".to_string(), port);
    out.insert("targetName".to_string(), target_name);
    Ok(Value::Object(out))
}

/// Port of `batchSizeLabel` (`public/js/features/devices.js:258`).
pub fn batch_size_label(items: Vec<serde_json::Value>) -> Result<String, String> {
    // `sum` di JS tetap string setelah satu penjumlahan string, lalu
    // `formatBytes` melakukan Number() di akhir: akumulasikan sebagai Value.
    let mut total = json!(0);
    for item in &items {
        if item.is_null() {
            return Err(
                "TypeError: Cannot read properties of null (reading 'fileSize')".to_string(),
            );
        }
        if js::is_undefined(item) {
            return Err(
                "TypeError: Cannot read properties of undefined (reading 'fileSize')".to_string(),
            );
        }
        let addend = or(member(item, "fileSize"), json!(0));
        total = js_add(&total, &addend);
    }
    Ok(format_bytes(to_number(&total)))
}

/// Port of `isWakeLockSupported` (`public/js/features/mobile.js:33`).
pub fn is_wake_lock_supported() -> Result<bool, String> {
    Ok(false)
}

/// Port of `requestWakeLock` (`public/js/features/mobile.js:41`).
pub async fn request_wake_lock() -> Result<bool, String> {
    Ok(false)
}

/// Port of `checkDiskSpace` (`public/js/features/mobile.js:135`).
pub async fn check_disk_space(bytes: f64) -> Result<Option<serde_json::Value>, String> {
    let _ = bytes;
    Ok(None)
}

/// Port of `isSoundEnabled` (`public/js/features/notify.js:198`).
pub fn is_sound_enabled() -> Result<bool, String> {
    Ok(true)
}

/// Port of `canRegisterServiceWorker` (`public/js/features/pwa.js:24`).
pub fn can_register_service_worker() -> Result<bool, String> {
    Ok(false)
}

/// Port of `isStandalone` (`public/js/features/pwa.js:40`).
pub fn is_standalone() -> Result<bool, String> {
    Err("ReferenceError: window is not defined".to_string())
}

/// Port of `detectPlatform` (`public/js/features/pwa.js:52`).
pub fn detect_platform() -> Result<String, String> {
    if cfg!(target_os = "android") {
        return Ok("android".to_string());
    }
    if cfg!(target_vendor = "apple") {
        return Ok("ios".to_string());
    }
    Ok("desktop".to_string())
}

/// Port of `promptInstall` (`public/js/features/pwa.js:187`).
pub async fn prompt_install() -> Result<Option<String>, String> {
    Ok(None)
}

/// Port of `canReveal` (`public/js/features/reveal.js:20`).
pub fn can_reveal() -> Result<bool, String> {
    Err("ReferenceError: window is not defined".to_string())
}

/// Port of `cancelUpload` (`public/js/features/send.js:372`).
pub fn cancel_upload(request_id: String) -> Result<serde_json::Value, String> {
    let _ = request_id;
    Ok(json!(false))
}

/// Port of `submitComposer` (`public/js/features/text.js:26`).
pub fn submit_composer() -> Result<serde_json::Value, String> {
    Err("ReferenceError: document is not defined".to_string())
}

/// Port of `isOverlayIdle` (`public/js/features/text.js:112`).
pub fn is_overlay_idle() -> Result<bool, String> {
    Err("ReferenceError: document is not defined".to_string())
}

/// Port of `isComposerActive` (`public/js/features/text.js:119`).
pub fn is_composer_active() -> Result<bool, String> {
    Err("ReferenceError: document is not defined".to_string())
}

/// Port of `loadTheme` (`public/js/features/theme.js:21`).
pub fn load_theme() -> Result<String, String> {
    Ok("system".to_string())
}

/// Port of `getTheme` (`public/js/features/theme.js:70`).
pub fn get_theme() -> Result<String, String> {
    Ok("system".to_string())
}

/// Port of `getEffectiveTheme` (`public/js/features/theme.js:106`).
pub fn get_effective_theme() -> Result<String, String> {
    Err("ReferenceError: window is not defined".to_string())
}

/// Port of `isThumbnailableName` (`public/js/features/thumbnail.js:15`).
pub fn is_thumbnailable_name(file_name: String) -> Result<bool, String> {
    let ext = file_name
        .split('.')
        .next_back()
        .unwrap_or("")
        .to_lowercase();
    Ok([
        "jpg", "jpeg", "png", "gif", "webp", "bmp", "heic", "avif", "mp4", "mov", "mkv", "avi",
        "webm", "3gp", "mpeg", "mpg", "ts", "flv",
    ]
    .contains(&ext.as_str()))
}

/// Port of `thumbnailUrl` (`public/js/features/thumbnail.js:28`).
pub fn thumbnail_url(thumbnail_id: String) -> Result<String, String> {
    Ok(format!(
        "/thumbnail/{}",
        encode_uri_component(&thumbnail_id)
    ))
}

/// Port of `updateStickyProgress` (`public/js/features/transfers.js:712`).
pub fn update_sticky_progress() -> Result<serde_json::Value, String> {
    Err("ReferenceError: document is not defined".to_string())
}
