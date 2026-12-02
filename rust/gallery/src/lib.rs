//! Galeri Android lewat MediaStore.
//!
//! Berkas yang diterima LAN DROP mendarat di folder aplikasi
//! (`Android/data/<paket>/files/Download`), dan folder itu tidak pernah
//! diindeks sistem — jadi foto dan video tidak muncul di Galeri. Plugin ini
//! memindahkannya ke koleksi media Android sebelum riwayat dan frame
//! `transfer-saved` mencatat lokasinya.
//!
//! Di desktop plugin ini tidak melakukan apa pun: berkas tetap di folder
//! simpan biasa.

use serde::{Deserialize, Serialize};
use tauri::plugin::{Builder, PluginHandle, TauriPlugin};
use tauri::Runtime;

/// Satu berkas yang akan dipindah ke koleksi media.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublishRequest {
    /// Path absolut berkas di folder simpan aplikasi.
    pub path: String,
    /// Nama berkas (boleh sudah diberi akhiran `(1)`).
    pub name: String,
    /// MIME yang sudah dipastikan dari ekstensi, mis. `image/jpeg`.
    pub mime: String,
    /// `images` | `video` | `audio` | `downloads`.
    pub collection: String,
    /// Folder tujuan relatif terhadap akar storage, mis. `Pictures/LAN DROP`.
    pub relative_dir: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublishResult {
    /// Lokasi yang bisa dibaca manusia, untuk riwayat.
    pub location: String,
    /// URI MediaStore (kosong di jalur lama).
    pub uri: String,
}

pub struct Gallery<R: Runtime>(PluginHandle<R>);

impl<R: Runtime> Gallery<R> {
    /// Salin ke koleksi media lalu hapus berkas sumber.
    #[cfg(target_os = "android")]
    pub fn publish(&self, request: PublishRequest) -> tauri::Result<PublishResult> {
        self.0
            .run_mobile_plugin("publish", request)
            .map_err(Into::into)
    }

    #[cfg(not(target_os = "android"))]
    pub fn publish(&self, _request: PublishRequest) -> tauri::Result<PublishResult> {
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "galeri hanya tersedia di Android",
        )
        .into())
    }
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("gallery")
        .setup(|app, api| {
            #[cfg(target_os = "android")]
            {
                use tauri::Manager;

                let handle =
                    api.register_android_plugin("id.hanxthvy.landrop.gallery", "GalleryPlugin")?;
                app.manage(Gallery(handle));
            }
            #[cfg(not(target_os = "android"))]
            {
                let _ = (app, api);
            }
            Ok(())
        })
        .build()
}
