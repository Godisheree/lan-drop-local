//! Titik sambung pasca-simpan.
//!
//! Setelah berkas diterima selesai di-rename dari `.part`, pemilik aplikasi
//! boleh memindahkannya keluar folder simpan — di Android itu berarti
//! menyalinnya ke Galeri lewat MediaStore, karena folder `Android/data`
//! tidak pernah diindeks sistem.
//!
//! Inti tetap tidak tahu apa pun soal platform: modul ini hanya menyimpan
//! satu hook opsional dan menanyakan hasilnya. Hook berjalan di thread
//! blocking (pemanggil memakai `spawn_blocking`), jadi aman melakukan I/O
//! sebesar apa pun tanpa menahan worker async.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

type Hook = Box<dyn Fn(&Path) -> Option<PathBuf> + Send + Sync>;

static HOOK: OnceLock<Hook> = OnceLock::new();

/// Daftarkan hook. Hanya panggilan pertama yang berlaku.
pub fn set_after_save(hook: Hook) {
    let _ = HOOK.set(hook);
}

pub fn has_hook() -> bool {
    HOOK.get().is_some()
}

/// `None` = berkas tetap di tempatnya; `Some(path)` = lokasi baru yang
/// harus dipakai untuk riwayat dan frame `transfer-saved`.
pub fn after_save(path: &Path) -> Option<PathBuf> {
    HOOK.get().and_then(|hook| hook(path))
}
