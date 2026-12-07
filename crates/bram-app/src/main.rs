use bram_core::lifecycle::AppLifecycle;
use bram_storage::SecureStore;

fn main() {
    let mut lifecycle = AppLifecycle::new();
    if let Err(err) = lifecycle.start() {
        eprintln!("Failed to start Bram Native lifecycle: {err}");
        std::process::exit(1);
    }

    // Verify isolated DPAPI secure store path is configured (never touches Electron/Tauri profiles).
    let _store = SecureStore::default_native();

    if let Err(err) = bram_ui::run() {
        eprintln!("Bram Native UI exited with error: {err}");
        let _ = lifecycle.shutdown();
        std::process::exit(1);
    }

    let _ = lifecycle.shutdown();
}
