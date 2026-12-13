//! JS bindings for `public/js/features/`: generated from the signatures in `port.rs` by rust-anything.
//! Regenerate with `rust-anything refresh` after changing them.

use napi_derive::napi;

pub mod js;
pub mod port;
pub mod wire;

#[allow(unused_imports)]
use serde_json::Value;
pub mod utf16;

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown panic".into())
}

#[allow(dead_code)]
fn run<T>(f: impl FnOnce() -> Result<T, String>) -> napi::Result<T> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(result) => result.map_err(napi::Error::from_reason),
        Err(payload) => Err(napi::Error::from_reason(format!(
            "Rust panic: {}",
            panic_message(&*payload)
        ))),
    }
}

#[allow(dead_code)]
async fn run_async<T>(f: impl std::future::Future<Output = Result<T, String>>) -> napi::Result<T> {
    use futures::FutureExt as _;
    match std::panic::AssertUnwindSafe(f).catch_unwind().await {
        Ok(result) => result.map_err(napi::Error::from_reason),
        Err(payload) => Err(napi::Error::from_reason(format!(
            "Rust panic: {}",
            panic_message(&*payload)
        ))),
    }
}

/// `closeTopModal`.
#[napi(js_name = "closeTopModal")]
pub fn close_top_modal() -> napi::Result<bool> {
    run(move || {
        let out = port::close_top_modal()?;
        Ok(out)
    })
}

/// `hasOpenModal`.
#[napi(js_name = "hasOpenModal")]
pub fn has_open_modal() -> napi::Result<bool> {
    run(move || {
        let out = port::has_open_modal()?;
        Ok(out)
    })
}

/// `openModal`.
#[napi(js_name = "openModal")]
pub fn open_modal(modal_id: String, opts: String) -> napi::Result<String> {
    run(move || {
        let opts = crate::js::from_json(&opts)?;
        let out = port::open_modal(modal_id, opts)?;
        crate::js::to_json(&out)
    })
}

/// `openConnectPanel`.
#[napi(js_name = "openConnectPanel")]
pub fn open_connect_panel() -> napi::Result<String> {
    run(move || {
        let out = port::open_connect_panel()?;
        crate::js::to_json(&out)
    })
}

/// `toTransferTarget`.
#[napi(js_name = "toTransferTarget")]
pub fn to_transfer_target(device: String) -> napi::Result<String> {
    run(move || {
        let device = crate::js::from_json(&device)?;
        let out = port::to_transfer_target(device)?;
        crate::js::to_json(&out)
    })
}

/// `batchSizeLabel`.
#[napi(js_name = "batchSizeLabel")]
pub fn batch_size_label(items: String) -> napi::Result<String> {
    run(move || {
        let items = crate::js::from_json(&items)?;
        let out = port::batch_size_label(items)?;
        Ok(out)
    })
}

/// `isWakeLockSupported`.
#[napi(js_name = "isWakeLockSupported")]
pub fn is_wake_lock_supported() -> napi::Result<bool> {
    run(move || {
        let out = port::is_wake_lock_supported()?;
        Ok(out)
    })
}

/// `requestWakeLock`.
#[napi(js_name = "requestWakeLock")]
pub async fn request_wake_lock() -> napi::Result<bool> {
    run_async(async move {
        let out = port::request_wake_lock().await?;
        Ok(out)
    })
    .await
}

/// `checkDiskSpace`.
#[napi(js_name = "checkDiskSpace")]
pub async fn check_disk_space(bytes: f64) -> napi::Result<String> {
    run_async(async move {
        let out = port::check_disk_space(bytes).await?;
        crate::js::to_json(&out)
    })
    .await
}

/// `isSoundEnabled`.
#[napi(js_name = "isSoundEnabled")]
pub fn is_sound_enabled() -> napi::Result<bool> {
    run(move || {
        let out = port::is_sound_enabled()?;
        Ok(out)
    })
}

/// `canRegisterServiceWorker`.
#[napi(js_name = "canRegisterServiceWorker")]
pub fn can_register_service_worker() -> napi::Result<bool> {
    run(move || {
        let out = port::can_register_service_worker()?;
        Ok(out)
    })
}

/// `isStandalone`.
#[napi(js_name = "isStandalone")]
pub fn is_standalone() -> napi::Result<bool> {
    run(move || {
        let out = port::is_standalone()?;
        Ok(out)
    })
}

/// `detectPlatform`.
#[napi(js_name = "detectPlatform")]
pub fn detect_platform() -> napi::Result<String> {
    run(move || {
        let out = port::detect_platform()?;
        Ok(out)
    })
}

/// `promptInstall`.
#[napi(js_name = "promptInstall")]
pub async fn prompt_install() -> napi::Result<Option<String>> {
    run_async(async move {
        let out = port::prompt_install().await?;
        Ok(out)
    })
    .await
}

/// `canReveal`.
#[napi(js_name = "canReveal")]
pub fn can_reveal() -> napi::Result<bool> {
    run(move || {
        let out = port::can_reveal()?;
        Ok(out)
    })
}

/// `cancelUpload`.
#[napi(js_name = "cancelUpload")]
pub fn cancel_upload(request_id: String) -> napi::Result<String> {
    run(move || {
        let out = port::cancel_upload(request_id)?;
        crate::js::to_json(&out)
    })
}

/// `submitComposer`.
#[napi(js_name = "submitComposer")]
pub fn submit_composer() -> napi::Result<String> {
    run(move || {
        let out = port::submit_composer()?;
        crate::js::to_json(&out)
    })
}

/// `isOverlayIdle`.
#[napi(js_name = "isOverlayIdle")]
pub fn is_overlay_idle() -> napi::Result<bool> {
    run(move || {
        let out = port::is_overlay_idle()?;
        Ok(out)
    })
}

/// `isComposerActive`.
#[napi(js_name = "isComposerActive")]
pub fn is_composer_active() -> napi::Result<bool> {
    run(move || {
        let out = port::is_composer_active()?;
        Ok(out)
    })
}

/// `loadTheme`.
#[napi(js_name = "loadTheme")]
pub fn load_theme() -> napi::Result<String> {
    run(move || {
        let out = port::load_theme()?;
        Ok(out)
    })
}

/// `getTheme`.
#[napi(js_name = "getTheme")]
pub fn get_theme() -> napi::Result<String> {
    run(move || {
        let out = port::get_theme()?;
        Ok(out)
    })
}

/// `getEffectiveTheme`.
#[napi(js_name = "getEffectiveTheme")]
pub fn get_effective_theme() -> napi::Result<String> {
    run(move || {
        let out = port::get_effective_theme()?;
        Ok(out)
    })
}

/// `isThumbnailableName`.
#[napi(js_name = "isThumbnailableName")]
pub fn is_thumbnailable_name(file_name: String) -> napi::Result<bool> {
    run(move || {
        let out = port::is_thumbnailable_name(file_name)?;
        Ok(out)
    })
}

/// `thumbnailUrl`.
#[napi(js_name = "thumbnailUrl")]
pub fn thumbnail_url(thumbnail_id: String) -> napi::Result<String> {
    run(move || {
        let out = port::thumbnail_url(thumbnail_id)?;
        Ok(out)
    })
}

/// `updateStickyProgress`.
#[napi(js_name = "updateStickyProgress")]
pub fn update_sticky_progress() -> napi::Result<String> {
    run(move || {
        let out = port::update_sticky_progress()?;
        crate::js::to_json(&out)
    })
}

// ---- the binary wire ------------------------------------------------------------------------

type WireBuffers = (
    napi::bindgen_prelude::Uint8Array,
    napi::bindgen_prelude::Uint8Array,
    napi::bindgen_prelude::Uint32Array,
);

thread_local! {
    static WIRE: std::cell::RefCell<Option<WireBuffers>> = const { std::cell::RefCell::new(None) };
    static PENDING: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
    static SCRATCH: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Registers the argument, result and argument-length buffers `index.cjs` uses.
#[napi(js_name = "rustAnythingWireInit")]
pub fn rust_anything_wire_init(
    input: napi::bindgen_prelude::Uint8Array,
    output: napi::bindgen_prelude::Uint8Array,
    len: napi::bindgen_prelude::Uint32Array,
) {
    WIRE.with(|w| *w.borrow_mut() = Some((input, output, len)));
}

/// Copies a result that did not fit into the (now larger) result buffer.
#[napi(js_name = "rustAnythingWireFlush")]
pub fn rust_anything_wire_flush() -> f64 {
    let bytes = PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()));
    WIRE.with(|w| {
        let mut w = w.borrow_mut();
        let Some((_, output, _)) = w.as_mut() else {
            return -1.0;
        };
        // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
        let out = unsafe { output.as_mut() };
        let n = bytes.len().min(out.len());
        out[..n].copy_from_slice(&bytes[..n]);
        n as f64
    })
}

/// Reads the argument bytes (`wLen[0]` of them), runs `f`, and writes its result; a negative
/// return is the size of a result that did not fit, kept for `rustAnythingWireFlush`.
fn wire_io(
    f: impl FnOnce(&mut wire::Reader, &mut wire::Writer) -> Result<(), String>,
) -> napi::Result<f64> {
    WIRE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some((input, output, len)) = guard.as_mut() else {
            return Err(napi::Error::from_reason(
                "rust-anything: the wire buffers are not registered",
            ));
        };
        let len = (len.first().copied().unwrap_or(0) as usize).min(input.len());
        let mut w = wire::Writer(SCRATCH.with(|s| std::mem::take(&mut *s.borrow_mut())));
        w.0.clear();
        let result = run(|| f(&mut wire::Reader::new(&input[..len]), &mut w));
        let keep = |w: wire::Writer| SCRATCH.with(|s| *s.borrow_mut() = w.0);
        match result {
            // A result of another shape than the TS type: JS runs the call through JSON.
            Err(e) if e.reason.starts_with(wire::MISMATCH) => {
                keep(w);
                return Ok(f64::NAN);
            }
            Err(e) => {
                keep(w);
                let mut m = wire::Writer::default();
                m.string16(&e.reason);
                // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
                let out = unsafe { output.as_mut() };
                if m.0.len() > out.len() {
                    return Err(e);
                }
                out[..m.0.len()].copy_from_slice(&m.0);
                return Ok(f64::INFINITY);
            }
            Ok(()) => {}
        }
        // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
        let out = unsafe { output.as_mut() };
        let n = w.0.len();
        if n > out.len() {
            PENDING.with(|p| *p.borrow_mut() = w.0);
            return Ok(-(n as f64));
        }
        out[..n].copy_from_slice(&w.0);
        keep(w);
        Ok(n as f64)
    })
}

/// `closeTopModal` over the binary wire.
#[napi(js_name = "closeTopModalWire")]
pub fn close_top_modal_wire() -> napi::Result<f64> {
    wire_io(|_r, w| {
        let out = &port::close_top_modal()?;
        w.bool(*out);
        Ok(())
    })
}

/// `hasOpenModal` over the binary wire.
#[napi(js_name = "hasOpenModalWire")]
pub fn has_open_modal_wire() -> napi::Result<f64> {
    wire_io(|_r, w| {
        let out = &port::has_open_modal()?;
        w.bool(*out);
        Ok(())
    })
}

static S_OPEN_MODAL_OUT: wire::Schema = wire::Schema::Dyn;

/// `openModal` over the binary wire.
#[napi(js_name = "openModalWire")]
pub fn open_modal_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let modal_id: String = r.string16()?;
        let opts: Option<serde_json::Value> = wire::read_dyn_opt(r)?;
        let out = &port::open_modal(modal_id, opts)?;
        wire::write_value(w, out, &S_OPEN_MODAL_OUT)?;
        Ok(())
    })
}

static S_OPEN_CONNECT_PANEL_OUT: wire::Schema = wire::Schema::Dyn;

/// `openConnectPanel` over the binary wire.
#[napi(js_name = "openConnectPanelWire")]
pub fn open_connect_panel_wire() -> napi::Result<f64> {
    wire_io(|_r, w| {
        let out = &port::open_connect_panel()?;
        wire::write_value(w, out, &S_OPEN_CONNECT_PANEL_OUT)?;
        Ok(())
    })
}

static S_TO_TRANSFER_TARGET_0: wire::Schema = wire::Schema::Dyn;
static S_TO_TRANSFER_TARGET_OUT: wire::Schema = wire::Schema::Obj(&[
    ("ip", wire::Schema::Str16),
    ("port", wire::Schema::Num),
    ("targetName", wire::Schema::Str16),
]);

/// `toTransferTarget` over the binary wire.
#[napi(js_name = "toTransferTargetWire")]
pub fn to_transfer_target_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let device: serde_json::Value = wire::read_value(r, &S_TO_TRANSFER_TARGET_0)?;
        let out = &port::to_transfer_target(device)?;
        wire::write_value(w, out, &S_TO_TRANSFER_TARGET_OUT)?;
        Ok(())
    })
}

static S_BATCH_SIZE_LABEL_0: wire::Schema =
    wire::Schema::List(&wire::Schema::Obj(&[("fileSize", wire::Schema::Num)]));

/// `batchSizeLabel` over the binary wire.
#[napi(js_name = "batchSizeLabelWire")]
pub fn batch_size_label_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let items: Vec<serde_json::Value> =
            r.list(|r| wire::read_value(r, S_BATCH_SIZE_LABEL_0.inner()))?;
        let out = &port::batch_size_label(items)?;
        w.string16(out);
        Ok(())
    })
}

/// `isWakeLockSupported` over the binary wire.
#[napi(js_name = "isWakeLockSupportedWire")]
pub fn is_wake_lock_supported_wire() -> napi::Result<f64> {
    wire_io(|_r, w| {
        let out = &port::is_wake_lock_supported()?;
        w.bool(*out);
        Ok(())
    })
}

/// `isSoundEnabled` over the binary wire.
#[napi(js_name = "isSoundEnabledWire")]
pub fn is_sound_enabled_wire() -> napi::Result<f64> {
    wire_io(|_r, w| {
        let out = &port::is_sound_enabled()?;
        w.bool(*out);
        Ok(())
    })
}

/// `canRegisterServiceWorker` over the binary wire.
#[napi(js_name = "canRegisterServiceWorkerWire")]
pub fn can_register_service_worker_wire() -> napi::Result<f64> {
    wire_io(|_r, w| {
        let out = &port::can_register_service_worker()?;
        w.bool(*out);
        Ok(())
    })
}

/// `isStandalone` over the binary wire.
#[napi(js_name = "isStandaloneWire")]
pub fn is_standalone_wire() -> napi::Result<f64> {
    wire_io(|_r, w| {
        let out = &port::is_standalone()?;
        w.bool(*out);
        Ok(())
    })
}

/// `detectPlatform` over the binary wire.
#[napi(js_name = "detectPlatformWire")]
pub fn detect_platform_wire() -> napi::Result<f64> {
    wire_io(|_r, w| {
        let out = &port::detect_platform()?;
        w.string16(out);
        Ok(())
    })
}

/// `canReveal` over the binary wire.
#[napi(js_name = "canRevealWire")]
pub fn can_reveal_wire() -> napi::Result<f64> {
    wire_io(|_r, w| {
        let out = &port::can_reveal()?;
        w.bool(*out);
        Ok(())
    })
}

static S_CANCEL_UPLOAD_OUT: wire::Schema = wire::Schema::Dyn;

/// `cancelUpload` over the binary wire.
#[napi(js_name = "cancelUploadWire")]
pub fn cancel_upload_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let request_id: String = r.string16()?;
        let out = &port::cancel_upload(request_id)?;
        wire::write_value(w, out, &S_CANCEL_UPLOAD_OUT)?;
        Ok(())
    })
}

static S_SUBMIT_COMPOSER_OUT: wire::Schema = wire::Schema::Dyn;

/// `submitComposer` over the binary wire.
#[napi(js_name = "submitComposerWire")]
pub fn submit_composer_wire() -> napi::Result<f64> {
    wire_io(|_r, w| {
        let out = &port::submit_composer()?;
        wire::write_value(w, out, &S_SUBMIT_COMPOSER_OUT)?;
        Ok(())
    })
}

/// `isOverlayIdle` over the binary wire.
#[napi(js_name = "isOverlayIdleWire")]
pub fn is_overlay_idle_wire() -> napi::Result<f64> {
    wire_io(|_r, w| {
        let out = &port::is_overlay_idle()?;
        w.bool(*out);
        Ok(())
    })
}

/// `isComposerActive` over the binary wire.
#[napi(js_name = "isComposerActiveWire")]
pub fn is_composer_active_wire() -> napi::Result<f64> {
    wire_io(|_r, w| {
        let out = &port::is_composer_active()?;
        w.bool(*out);
        Ok(())
    })
}

/// `loadTheme` over the binary wire.
#[napi(js_name = "loadThemeWire")]
pub fn load_theme_wire() -> napi::Result<f64> {
    wire_io(|_r, w| {
        let out = &port::load_theme()?;
        w.string16(out);
        Ok(())
    })
}

/// `getTheme` over the binary wire.
#[napi(js_name = "getThemeWire")]
pub fn get_theme_wire() -> napi::Result<f64> {
    wire_io(|_r, w| {
        let out = &port::get_theme()?;
        w.string16(out);
        Ok(())
    })
}

/// `getEffectiveTheme` over the binary wire.
#[napi(js_name = "getEffectiveThemeWire")]
pub fn get_effective_theme_wire() -> napi::Result<f64> {
    wire_io(|_r, w| {
        let out = &port::get_effective_theme()?;
        w.string16(out);
        Ok(())
    })
}

/// `isThumbnailableName` over the binary wire.
#[napi(js_name = "isThumbnailableNameWire")]
pub fn is_thumbnailable_name_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let file_name: String = r.string16()?;
        let out = &port::is_thumbnailable_name(file_name)?;
        w.bool(*out);
        Ok(())
    })
}

/// `thumbnailUrl` over the binary wire.
#[napi(js_name = "thumbnailUrlWire")]
pub fn thumbnail_url_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let thumbnail_id: String = r.string16()?;
        let out = &port::thumbnail_url(thumbnail_id)?;
        w.string16(out);
        Ok(())
    })
}

static S_UPDATE_STICKY_PROGRESS_OUT: wire::Schema = wire::Schema::Dyn;

/// `updateStickyProgress` over the binary wire.
#[napi(js_name = "updateStickyProgressWire")]
pub fn update_sticky_progress_wire() -> napi::Result<f64> {
    wire_io(|_r, w| {
        let out = &port::update_sticky_progress()?;
        wire::write_value(w, out, &S_UPDATE_STICKY_PROGRESS_OUT)?;
        Ok(())
    })
}
