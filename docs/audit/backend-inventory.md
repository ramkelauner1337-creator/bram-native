# Bram Electron 0.1.3 — Backend & API Inventory

**Source:** `E:\analogdiscord\bram\supabase\` & `E:\analogdiscord\bram\src\lib\`  
**Policy:** Production Supabase schema, RLS, RPCs, Edge Functions, and LiveKit server contracts are **READ-ONLY** and preserved verbatim. No secrets or tokens are recorded here.

## 1. Supabase PostgreSQL Tables (14 tables)
- `public.profiles`
- `public.servers`
- `public.server_members`
- `public.server_bans`
- `public.categories`
- `public.channels`
- `public.channel_allowed_members`
- `public.invites`
- `public.dm_conversations`
- `public.messages`
- `public.message_reactions`
- `public.read_states`
- `public.friendships`
- `public.blocks`

## 2. Supabase RPC Functions (49 functions in `setup.sql`)
- **Auth & Profiles:** `require_auth`, `handle_new_user`, `profiles_before_update`, `username_available`, `set_nickname`
- **Servers & Channels:** `create_server`, `update_server`, `delete_server`, `join_server`, `leave_server`, `transfer_ownership`, `reorder_categories`, `reorder_channels`, `set_channel_allowed_members`, `categories_guard`, `channels_guard`, `channel_server`
- **Moderation & Roles:** `member_role`, `has_server_role`, `set_member_role`, `kick_member`, `ban_member`, `unban_member`, `is_server_member`, `shares_server_with`
- **Invites:** `create_invite`, `preview_invite`, `revoke_invite`, `random_code`
- **Messaging & Unread:** `messages_before_insert`, `edit_message`, `delete_message`, `reactions_before_insert`, `reactions_sync`, `extract_mentions`, `validate_attachments`, `mark_read`, `get_unread_counts`
- **Access & Privacy:** `can_view_channel`, `can_send_channel`, `can_send_dm`, `can_view_message`, `is_dm_participant`, `dm_other_user`, `are_friends`, `is_blocked_between`, `realtime_topic_allowed`, `voice_access`, `try_uuid`

## 3. Supabase Edge Functions (4 functions)
1. `account-security` — account security / MFA / password / session controls
2. `livekit-token` — issues signed LiveKit JWT room tokens after verifying `voice_access`
3. `steam-login` — Steam OpenID authentication flow exchanging Steam identity for Supabase session
4. `voice-sfu` — legacy/fallback SFU signaling & token coordination

## 4. Supabase Realtime & Storage
- **Realtime:** WebSocket Phoenix protocol (`postgres_changes` for messages/reactions/servers/channels/friendships, `broadcast` for typing/P2P signaling/calls, `presence` for online status & voice roster).
- **Storage:** Private `attachments` bucket (50 MB limit, resumable TUS upload + signed download grants), avatars/banners buckets.

## 5. LiveKit Media
- Client requests room token from Supabase Edge Function `livekit-token`, then connects to LiveKit server URL via WebRTC/LiveKit signaling for audio, camera video, and screen share tracks.
