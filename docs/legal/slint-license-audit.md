# Bram Native — Slint License Audit

**Date:** 2026-12-08  
**Crate & Version:** `slint = "1.19.1"`, `slint-build = "1.19.1"`  
**Target:** Windows 11 x64 Desktop Application (`E:\analogdiscord\bram-native`)  

## 1. Licensing Options Evaluated
1. **GNU GPLv3:** Free for open-source projects distributed under GPLv3.
2. **Slint Royalty-Free Desktop/Mobile/Web License (`Royalty-free-1.2` / current Slint Royalty-Free License):** Free of charge for proprietary desktop applications (Windows/macOS/Linux) provided mandatory attribution requirements are met (displaying the "Made with Slint" badge/attribution in the application's About section and documentation).
3. **Commercial License:** Paid license removing attribution requirements and adding commercial SLA/support. Not purchased or accepted without explicit user approval.

## 2. Selected License Model
- **Selected:** **Slint Royalty-Free License** (confirmed by user).
- **Attribution Implemented:** Dedicated `О приложении` / About section in `Settings` displaying `"Made with Slint (v1.19.1)"` and third-party license summary.
- **Compliance Note:** Before public commercial distribution, verify the exact current text of the Slint Royalty-Free License (`LICENSE.md` in the `slint` 1.19.1 crate) and bundle required third-party notices (`NOTICE.txt` alongside `bram-native.exe`).
