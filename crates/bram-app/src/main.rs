#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use bram_core::lifecycle::AppLifecycle;
use bram_media::CaptureConfig;
use bram_p2p::MigrationJournal;
use bram_platform_windows::running_process_names;
use bram_storage::SecureStore;
use bram_supabase::SupabaseConfig;

fn main() {
    let mut lifecycle = AppLifecycle::new();
    if let Err(err) = lifecycle.start() {
        eprintln!("Failed to start Bram Native lifecycle: {err}");
        std::process::exit(1);
    }

    // Isolated DPAPI secure store (never touches Electron/Tauri profiles).
    let store = SecureStore::default_native();
    let _journal_ready = MigrationJournal::load(&store).is_ok();
    let _capture_cfg = CaptureConfig::default_1080p60();
    let _sb_configured = SupabaseConfig::from_env().is_ok();
    let _procs_ok = running_process_names().is_ok();

    if let Err(err) = bram_ui::run() {
        eprintln!("Bram Native UI exited with error: {err}");
        let _ = lifecycle.shutdown();
        std::process::exit(1);
    }

    let _ = lifecycle.shutdown();
}
