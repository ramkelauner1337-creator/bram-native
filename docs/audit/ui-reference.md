# Bram Electron 0.1.3 — UI Reference

**Source:** `E:\analogdiscord\bram\src\index.css` & `E:\analogdiscord\bram\src\components\`

## 1. Visual Theme Tokens
- **Color Scheme:** Dark (`color-scheme: dark`)
- **Primary Accent Gradient:**
  - `--a1`: `#a6360a` (Burnt Rust)
  - `--a2`: `#b44814` (Warm Rust Orange)
  - Gradient: `linear-gradient(135deg, #a6360a 0%, #b44814 100%)`
- **Base Surfaces:**
  - App Background / Overview: `#111212` (`bg-base-950`)
  - Panel / Card Surface: `#191a19` with `1px solid rgba(255, 255, 255, 0.08)`
  - Glass Surface: `rgba(29, 30, 29, 0.92)` (`#1c1d1c` when glass disabled), border `rgba(255, 255, 255, 0.06)`
  - Glass Strong: `rgba(22, 23, 22, 0.96)`, border `rgba(255, 255, 255, 0.08)`
  - Input Surface: `rgba(0, 0, 0, 0.30)` (focus: `rgba(0, 0, 0, 0.40)`, border `#b44814`)
- **Hero & Action Cards:**
  - Hero Background: `#111a0a` with gradient overlay `#0d150b`
  - Hero CTA Button: `#cef359` (Lime), hover `#e5ff94`, text `#141906`
  - Action Card Hover Border: `rgba(250, 140, 66, 0.60)` (`#fa8c42`)
  - Action Card Tones: default (`#7e341a` / `#f2a067`), `olive` (`#465622` / `#d7ed9c`), `rust` (`#763522` / `#ffc2a6`)
- **Typography:**
  - Font Family: `Inter` (variable woff2 in Electron reference)
  - Base Font Size: `15px * var(--font-scale)`
  - Text Colors: Primary `#e2e8f0` (slate-200), Strong `#ffffff`, Muted `#94a3b8` (slate-400), Placeholder `#64748b` (slate-500)
- **Radii & Controls:**
  - Buttons / Inputs: `12px` (`rounded-xl`), Hero button: `6px` (`rounded-md`), Panels/Cards: `8px` (`rounded-lg`), Icon buttons: `32x32px` (`h-8 w-8 rounded-lg`)

## 2. Layout Composition (`AppShell.tsx`)
1. **Top TitleBar (`TitleBar.tsx`):** Custom window chrome / drag region, app logo, network indicator, window controls (min/max/close).
2. **Left Server Rail (`ServerRail.tsx`):** ~68–72px vertical column with Home/Overview icon, server avatars, active indicator pill, add/join server button.
3. **Secondary Sidebar (`HomeSidebar.tsx` / `ChannelSidebar.tsx`):** ~240px column:
   - In Home mode: Overview, Friends, Direct Messages list.
   - In Server mode: Server header + dropdown, categorized text/voice channels, unread indicators, voice participant sub-list.
   - Bottom pinned **UserPanel (`UserPanel.tsx`):** Current user avatar, status dot, username, mute/deafen/settings icon buttons, active call bar when in voice.
4. **Main Content Area:** Flexible center pane:
   - `Overview` / `FriendsView` / `ChatView` (header + scrollable `MessageItem` list + `Composer` with attachments/emoji/voice msg) / `VoiceView` (video/screen grid + call controls) / `SettingsView` (sidebar tabs + content).
5. **Right Member List (`MemberList.tsx`):** ~240px collapsible column showing online/offline members grouped by role, badges, and game activity.

## 3. Screens & States
- **Auth States:** Connecting spinner, `SetupRequired` (missing Supabase config), `AuthScreen` (login/register/Steam), `MfaScreen` (TOTP challenge).
- **Interactive States:** Loading, empty, error banner, reconnecting, offline, disabled, hover, active, selected, modal overlays, context menus (`memberMenu`).
