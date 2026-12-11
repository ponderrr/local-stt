// Prevents an extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // WebKitGTK workarounds: Wayland protocol errors on some compositors (e.g. KDE)
    // and a black window on newer NVIDIA GPUs. Set before any thread starts.
    #[cfg(target_os = "linux")]
    #[allow(unsafe_code)]
    unsafe {
        std::env::set_var("GDK_BACKEND", "x11");
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }
    whispertype_lib::run()
}
