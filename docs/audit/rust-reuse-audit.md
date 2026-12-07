# Bram — Stage 2: Existing Rust Migration (`bramrust`) Reuse Audit

**Source:** `E:\analogdiscord\bramrust` (`migration/rust-stage-3.2.6.1b`, HEAD `1924e04`, READ-ONLY)

| Модуль (`src-tauri/src/`) | Существует | Зависит от Tauri | Другие зависимости | Тесты | Статус | Требуемые изменения |
|---|---|---|---|---|---|---|
| `error.rs` | Да | Нет | `serde` | 2 unit tests | `REUSABLE` | Перенести в `bram-core` с расширением доменов ошибок (Supabase, LiveKit, P2P, UI) |
| `logging.rs` | Да | Нет | `std` | 2 unit tests | `REUSABLE` | Перенести в `bram-core`, сохранить redaction токенов/паролей/путей |
| `lifecycle.rs` | Да | Нет | `std` | 2 unit tests | `REUSABLE` | Перенести в `bram-core`, адаптировать под native app lifecycle |
| `secure_store.rs` | Да | Нет | `windows-sys` (DPAPI), `serde`, `serde_json` | 4 unit tests | `REUSABLE` | Перенести в `bram-storage`: Windows DPAPI, atomic write, corruption protection, P2P/Auth isolation |
| `migration_transport.rs` | Да | Нет | `std::net`, `serde`, `uuid` | 7 unit tests | `REUSABLE AFTER REFACTOR` | Перенести в `bram-p2p` для миграции Electron → Native Rust (обновить допустимый Origin/token lifecycle) |
| `power.rs` | Да | Нет | `windows-sys` | — | `REUSABLE` | Перенести в `bram-platform-windows` (sleep/wake/power events) |
| `host.rs` | Да | Да (`tauri`) | `rfd`, `open`, `windows-sys` | 9 unit tests (drop/policy) | `REUSABLE AFTER REFACTOR` | Извлечь drop/path/URL policy и reparse-point checks в `bram-platform-windows`, полностью удалить зависимость от `tauri` |
| `drop_tests.rs` | Да | Частично | `host.rs` | Входят в `host` | `REUSABLE AFTER REFACTOR` | Перенести вместе с path/drop policy в `bram-platform-windows` |
| `commands.rs` | Да | Да (`tauri::command`) | `tauri`, `host`, `secure_store` | — | `DO NOT REUSE` | Заменяется прямыми вызовами Rust-сервисов без Tauri IPC |
| `main.rs` | Да | Да (`tauri::Builder`, `webview2-com`) | `tauri`, `tauri-plugin-*` | — | `DO NOT REUSE` | Полностью заменяется нативным Rust UI (`bram-app`) без WebView2 |
| `startup_probe.rs` | Да | Да (`tauri`) | `tauri` | — | `DO NOT REUSE` | Заменяется нативными benchmark-метриками `bram-app` |

## Ключевые выводы аудита
1. Чистые Rust-модули (`error.rs`, `logging.rs`, `lifecycle.rs`, `secure_store.rs`, `migration_transport.rs`, `power.rs`) уже не зависят от Tauri и покрыты 17+ unit-тестами.
2. Ни одна Tauri/WebView2 зависимость (`tauri`, `webview2-com`, `tauri-plugin-*`) не переносится в `E:\analogdiscord\bram-native`.
3. Вся бизнес-логика Supabase, P2P криптографии (Ed25519, ML-DSA-65, AES-256-GCM, TOFU), LiveKit, Screen Capture и Native UI будет реализована нативно на Rust.
