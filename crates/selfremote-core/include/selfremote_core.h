#ifndef SELFREMOTE_CORE_H
#define SELFREMOTE_CORE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct SelfRemoteRuntime SelfRemoteRuntime;

/// Callback invoked when a control message arrives (serialized as UTF-8 JSON for easy Swift Codable decoding).
typedef void (*SelfRemoteControlCallback)(void *user_ctx, const char *event_json);

/// Callback invoked when a hardware-encoded video frame arrives.
/// Pointer `data` is only valid during the callback; copy or wrap immediately.
typedef void (*SelfRemoteVideoCallback)(
    void *user_ctx,
    uint8_t codec,
    uint8_t flags,
    uint32_t window_id,
    uint64_t timestamp_us,
    uint16_t width,
    uint16_t height,
    const uint8_t *data,
    size_t data_len
);

/// Callback invoked on connection state changes (UTF-8 status message).
typedef void (*SelfRemoteStatusCallback)(void *user_ctx, const char *status);

/// Callback invoked when an encoded audio frame arrives (`StreamType::Audio` = 0x02).
/// `codec`: 1 = PCM S16LE, 2 = Opus, 3 = AAC-LC.
/// Pointer `data` is only valid during the callback; copy immediately.
typedef void (*SelfRemoteAudioCallback)(
    void *user_ctx,
    uint8_t codec,
    uint8_t flags,
    uint8_t channels,
    uint32_t sample_rate,
    uint64_t timestamp_us,
    const uint8_t *data,
    size_t data_len
);

/// Initialize Android TLS certificate verification (`rustls-platform-verifier`) with JNIEnv* and Android Context.
/// Must be called before any TLS / HTTPS / Iroh WAN calls on Android. No-op (returns 0) on non-Android platforms.
int32_t selfremote_init_android_tls(void *jni_env, void *app_context);

/// Configure process-wide config and cache directories (recommended on iOS/Android sandboxes).
/// Passing NULL or empty string clears the respective override. Returns 0 on success.
int32_t selfremote_set_app_dirs(const char *config_dir, const char *cache_dir);

SelfRemoteRuntime *selfremote_runtime_create(const char *device_name);

/// Create a SelfRemoteRuntime using an explicit `config_dir` for `identity.json` (falls back to default if NULL/empty).
SelfRemoteRuntime *selfremote_runtime_create_with_dir(const char *device_name, const char *config_dir);

void selfremote_runtime_destroy(SelfRemoteRuntime *rt);

/// Start Host QUIC server + mDNS advertisement.
/// Returns the bound UDP port (>0) on success, or 0 on failure.
/// Writes the 6-digit pairing PIN into `out_pin_buf` (must be >= 7 bytes).
uint16_t selfremote_start_host(
    SelfRemoteRuntime *rt,
    uint16_t bind_port,
    char *out_pin_buf,
    size_t out_pin_buf_len,
    SelfRemoteControlCallback on_control,
    SelfRemoteVideoCallback on_video,
    SelfRemoteStatusCallback on_status,
    void *user_ctx
);

/// Start browsing for SelfRemote Hosts on the LAN via mDNS.
int32_t selfremote_start_discovery(SelfRemoteRuntime *rt);

/// Toggle background UI-idle state (e.g. when all desktop user windows are closed).
/// When `is_idle == true`, active LAN mDNS query browsing stops (shutting down the user-space
/// mDNS daemon completely if Host advertisement is not active) and any unused prewarmed
/// relay `iroh::Endpoint` sleeps after a 60s grace period (#55). Active Host listeners and
/// live Client sessions are never interrupted.
int32_t selfremote_set_background_idle(SelfRemoteRuntime *rt, bool is_idle);

/// Returns a newly allocated JSON array of discovered peers. Caller must free with `selfremote_free_string`.
char *selfremote_list_peers_json(SelfRemoteRuntime *rt);

/// Connect as Client to a Host at `host_ip:port` using `pin`. Returns 0 on success.
int32_t selfremote_connect_client(
    SelfRemoteRuntime *rt,
    const char *host_ip,
    uint16_t port,
    const char *pin,
    SelfRemoteControlCallback on_control,
    SelfRemoteVideoCallback on_video,
    SelfRemoteStatusCallback on_status,
    void *user_ctx
);

/// Smart 5-layer cascading connect: accepts a 9-digit device code ("839 201 475"), a `openuu://` ticket,
/// a TrustedPeer `device_id`/`endpoint_id`, or `host[:port]` (IPv4 / IPv6 / DDNS domain).
/// Automatically cascades: LAN mDNS -> global IPv6 / STUN P2P -> relay at Cloudflare.
int32_t selfremote_connect_smart(
    SelfRemoteRuntime *rt,
    const char *target,
    uint16_t default_port,
    const char *pin,
    SelfRemoteControlCallback on_control,
    SelfRemoteVideoCallback on_video,
    SelfRemoteStatusCallback on_status,
    void *user_ctx
);

/// Notify the runtime that the OS network changed (e.g. Wi-Fi <-> Cellular / VPN switch)
/// so idle cached client iroh endpoints are invalidated and active endpoints re-probe.
void selfremote_notify_network_change(SelfRemoteRuntime *rt);

/// Returns JSON snapshot of local identity, 9-digit device code, live `openuu://` ticket, WAN config, and trusted peers.
/// Caller must free with `selfremote_free_string`.
char *selfremote_get_identity_json(SelfRemoteRuntime *rt);
/* 0 done, -1 bad call, -2 no key file, -3 other installation, -4 not saved */
int32_t selfremote_admin_enroll(SelfRemoteRuntime *rt, const char *root_file);

/// Updates and persists WAN configuration (`coord_url`, `relay_url`, `enable_public_fallback`, `allow_insecure_tls`).
int32_t selfremote_set_wan_config_json(SelfRemoteRuntime *rt, const char *wan_json);

/// Removes a trusted peer by `device_id` (revoking passwordless reconnect). Returns 0 if removed.
int32_t selfremote_remove_trusted_peer(SelfRemoteRuntime *rt, const char *device_id);

/// Enables or disables Host-side "always require access PIN" mode (disabling passwordless trusted-peer bypass).
/// Persisted in `identity.json`. Returns 0 on success.
int32_t selfremote_set_require_pin_always(SelfRemoteRuntime *rt, bool require_pin_always);

/// Updates and persists Host-side remote file manager & remote terminal policy in `identity.json`
/// and applies it immediately to any active Host session.
/// Pass NULL or empty string for `remote_files_root` to allow full user filesystem access.
int32_t selfremote_set_remote_tool_policy(
    SelfRemoteRuntime *rt,
    bool allow_remote_files,
    bool allow_remote_terminal,
    const char *remote_files_root
);

/// Revokes inbound passwordless authorization (`allow_inbound`) for all trusted peers on this Host.
/// Returns the number of revoked peers (>= 0) on success, or negative on error.
int32_t selfremote_revoke_all_inbound_trust(SelfRemoteRuntime *rt);

/// Sets whether subsequent client connects on this runtime request an ephemeral session (`no_trust = true`),
/// instructing the Host not to grant/use passwordless inbound trust and skipping client-side `trusted_peers` persistence.
int32_t selfremote_set_client_no_trust(SelfRemoteRuntime *rt, bool no_trust);

/// Generates a fresh pairing code (6-digit numeric if `strong_alphanumeric == false`, 8-char alphanumeric if `true`).
/// Caller must free with `selfremote_free_string`.
char *selfremote_generate_access_code(bool strong_alphanumeric);

/// Asynchronously probes online status of saved devices (`[{"id":"...","target":"..."}]`).
/// Invokes `on_result(user_ctx, results_json)` when finished.
int32_t selfremote_probe_devices_online(
    SelfRemoteRuntime *rt,
    const char *queries_json,
    SelfRemoteStatusCallback on_result,
    void *user_ctx
);

/// Disconnect current active session (Host client or Client connection).
void selfremote_disconnect(SelfRemoteRuntime *rt);

/// Update Host-side diagnostic metadata (permissions, target FPS, dynamic resolution, active stream count)
/// reported to Clients during Link Health Diagnostics.
int32_t selfremote_update_host_diag_state(
    SelfRemoteRuntime *rt,
    uint32_t active_streams,
    uint32_t target_fps,
    bool dynamic_res_enabled,
    bool has_screen_permission,
    bool has_input_permission
);

/// Run non-disruptive Link Health Diagnostics on `rt`'s currently connected live `PeerSession`.
/// Emits progress step strings via `on_progress` and final `LinkDiagReport` JSON via `on_result`.
int32_t selfremote_diagnose_active_session(
    SelfRemoteRuntime *rt,
    SelfRemoteStatusCallback on_progress,
    SelfRemoteStatusCallback on_result,
    void *user_ctx
);

/// Run standalone 5-layer Link Health Diagnostics against `target` using `pin` (with `diagnostic_only = true`,
/// so neither local sessions nor any active controller on the remote Host are disconnected).
/// Emits progress step strings via `on_progress` and final `LinkDiagReport` JSON via `on_result`.
int32_t selfremote_diagnose_target(
    SelfRemoteRuntime *rt,
    const char *target,
    uint16_t default_port,
    const char *pin,
    SelfRemoteStatusCallback on_progress,
    SelfRemoteStatusCallback on_result,
    void *user_ctx
);

/// Cancel any in-flight standalone or active link diagnostic task on `rt`.
void selfremote_cancel_diagnosis(SelfRemoteRuntime *rt);

/// Stop Host QUIC server, unregister mDNS, and disconnect any connected client.
void selfremote_stop_host(SelfRemoteRuntime *rt);

/// Send a video frame (Host -> Client). Returns 0 on success.
int32_t selfremote_send_video_frame(
    SelfRemoteRuntime *rt,
    uint8_t codec,
    uint8_t flags,
    uint32_t window_id,
    uint64_t timestamp_us,
    uint16_t width,
    uint16_t height,
    const uint8_t *data,
    size_t data_len
);

/// Register (or clear with NULL) a callback for incoming audio frames (`StreamType::Audio`).
int32_t selfremote_set_audio_callback(
    SelfRemoteRuntime *rt,
    SelfRemoteAudioCallback on_audio,
    void *user_ctx
);

/// Send an encoded audio frame (Host -> Client). Returns 0 on success.
int32_t selfremote_send_audio_frame(
    SelfRemoteRuntime *rt,
    uint8_t codec,
    uint8_t flags,
    uint8_t channels,
    uint32_t sample_rate,
    uint64_t timestamp_us,
    const uint8_t *data,
    size_t data_len
);

/// Send remote audio enable & host-speaker-mute preference (Client -> Host).
int32_t selfremote_send_voice(SelfRemoteRuntime *rt, const uint8_t *data, size_t data_len);
void selfremote_set_voice_state(SelfRemoteRuntime *rt, uint32_t state);
int32_t selfremote_send_audio_control(
    SelfRemoteRuntime *rt,
    bool enabled,
    bool mute_host
);

/// Send adaptive or manual video stream quality preference (Client -> Host).
/// `quality_mode`: 0=Auto, 1=High, 2=Balanced, 3=Smooth, 4=Low, 5=Locked Original.
/// Pass 0 for `max_long_edge` / `max_fps` / `max_bitrate_kbps` to use preset/auto defaults.
/// Set `hevc_unsupported` to true when the client cannot decode HEVC so the Host locks to H.264.
int32_t selfremote_send_stream_quality(
    SelfRemoteRuntime *rt,
    uint32_t quality_mode,
    uint32_t max_long_edge,
    uint32_t max_fps,
    uint32_t max_bitrate_kbps,
    bool prefer_hevc,
    bool hevc_unsupported
);

/// Send a mouse event (Client -> Host). event_type: 0=Move, 1=Down, 2=Up, 3=Drag.
int32_t selfremote_send_mouse_event(
    SelfRemoteRuntime *rt,
    uint32_t window_id,
    float x,
    float y,
    uint8_t event_type,
    uint32_t button,
    uint32_t click_count,
    uint32_t modifiers
);

/// Send a scroll event (Client -> Host).
int32_t selfremote_send_scroll_event(
    SelfRemoteRuntime *rt,
    uint32_t window_id,
    float x,
    float y,
    float delta_x,
    float delta_y,
    bool is_continuous,
    uint32_t modifiers
);

/// Send a continuous pixel scroll event with explicit scroll & momentum phases (Client -> Host).
/// `scroll_phase`: 0=none, 1=began, 2=changed, 4=ended.
/// `momentum_phase`: 0=none, 1=begin, 2=continue, 3=end.
int32_t selfremote_send_scroll_event_phased(
    SelfRemoteRuntime *rt,
    uint32_t window_id,
    float x,
    float y,
    float delta_x,
    float delta_y,
    bool is_continuous,
    uint32_t modifiers,
    uint32_t scroll_phase,
    uint32_t momentum_phase
);

/// Send a keyboard event (Client -> Host).
int32_t selfremote_send_key_event(
    SelfRemoteRuntime *rt,
    uint32_t window_id,
    uint32_t key_code,
    bool is_down,
    bool is_repeat,
    uint32_t modifiers
);

/// Send composed UTF-8 text from local IME (Client -> Host).
int32_t selfremote_send_text_commit(
    SelfRemoteRuntime *rt,
    uint32_t window_id,
    const char *utf8_text
);

/// Send a request for a keyframe (Client -> Host).
int32_t selfremote_request_keyframe(SelfRemoteRuntime *rt, uint32_t window_id);

/// Ask the other computer whether this side may use mouse and keyboard there (Client -> Host).
/// The answer arrives as the control event {"type":"host_state","can_control":true}.
int32_t selfremote_ask_host_state(SelfRemoteRuntime *rt);

/// Send cursor shape update (Host -> Client).
int32_t selfremote_send_cursor_update(
    SelfRemoteRuntime *rt,
    const char *kind,
    const uint8_t *png_data,
    size_t png_len,
    float hotspot_x,
    float hotspot_y
);

/// Send active window topology list as JSON array (Host -> Client).
/// Format: [{"window_id":123,"title":"WeChat","width":900,"height":600,"kind":0}]
int32_t selfremote_send_window_topology_json(
    SelfRemoteRuntime *rt,
    const char *windows_json
);

/// Request Host to resize a specific remote window to logical `(width, height)` (Client -> Host).
int32_t selfremote_send_resize_window(
    SelfRemoteRuntime *rt,
    uint32_t window_id,
    float width,
    float height
);

/// Send UTF-8 clipboard text to peer (bidirectional).
int32_t selfremote_send_clipboard_text(
    SelfRemoteRuntime *rt,
    const char *content_hash,
    const char *utf8_text
);

/// Send clipboard image bytes (PNG/JPEG) to peer (bidirectional).
int32_t selfremote_send_clipboard_image(
    SelfRemoteRuntime *rt,
    const char *content_hash,
    const char *mime_type,
    const uint8_t *image_data,
    size_t image_len
);

/// Forward a remote app notification banner (Host -> Client).
int32_t selfremote_send_notification(
    SelfRemoteRuntime *rt,
    const char *app_bundle_id,
    const char *title,
    const char *subtitle,
    const char *body,
    uint64_t timestamp_ms
);

/// Forward a remote app Dock unread badge update (Host -> Client).
int32_t selfremote_send_badge_update(
    SelfRemoteRuntime *rt,
    const char *app_bundle_id,
    const char *badge_text
);

/// Stream a local file over a dedicated QUIC Blob Stream (0x03) to drop into a remote window (Client -> Host).
int32_t selfremote_send_file_blob(
    SelfRemoteRuntime *rt,
    uint32_t window_id,
    float x,
    float y,
    const char *blob_id,
    const char *filename,
    const char *local_path
);

/// Cancel an in-flight incoming QUIC Blob Stream by its blob_id (aborts QUIC stream and cleans partial file).
int32_t selfremote_cancel_file_blob(const char *blob_id);

/// Send a JSON-encoded Remote File Manager RPC (`get_roots`, `list_dir`, `stat`, `mkdir`, `rename`, `delete`, `preview`).
int32_t selfremote_fs_request_json(SelfRemoteRuntime *rt, const char *req_json);

/// Stream a local file upload to the remote Host (`StreamType::FileTransfer`, resumable at `offset`, relay-paced).
int32_t selfremote_fs_upload_file(
    SelfRemoteRuntime *rt,
    const char *transfer_id,
    const char *local_path,
    const char *remote_path,
    uint64_t offset
);

/// Request a resumable file download from the remote Host into `local_dest_path` (or Downloads dir if NULL/empty).
int32_t selfremote_fs_download_file(
    SelfRemoteRuntime *rt,
    uint64_t req_id,
    const char *transfer_id,
    const char *remote_path,
    const char *local_dest_path,
    uint64_t offset
);

/// Cancel an in-flight bidirectional file transfer on both Client and Host.
int32_t selfremote_fs_cancel_transfer(SelfRemoteRuntime *rt, const char *transfer_id);

/// Open an interactive remote terminal (PTY / ConPTY) on the connected Host.
int32_t selfremote_term_open(
    SelfRemoteRuntime *rt,
    uint32_t term_id,
    uint32_t cols,
    uint32_t rows,
    const char *shell,
    const char *cwd
);

/// Write raw stdin bytes to an active remote terminal.
int32_t selfremote_term_write(
    SelfRemoteRuntime *rt,
    uint32_t term_id,
    const uint8_t *data,
    size_t data_len
);

/// Resize an active remote terminal (cols x rows).
int32_t selfremote_term_resize(
    SelfRemoteRuntime *rt,
    uint32_t term_id,
    uint32_t cols,
    uint32_t rows
);

/// Close an active remote terminal and terminate its Host shell.
int32_t selfremote_term_close(SelfRemoteRuntime *rt, uint32_t term_id);

/// Return flow-control credit bytes to the Host PTY after rendering `TermData`.
int32_t selfremote_term_send_credit(
    SelfRemoteRuntime *rt,
    uint32_t term_id,
    uint32_t credit_bytes
);

/// Request list of running apps/windows from Host (Client -> Host).
int32_t selfremote_request_app_list(SelfRemoteRuntime *rt);

/// Request list of running apps/windows and optionally installed (unopened) apps from Host (Client -> Host).
int32_t selfremote_request_app_list_ex(SelfRemoteRuntime *rt, bool include_installed);

/// Send Snug-style mobile viewport fitting & font zoom specification to Host (Client -> Host).
int32_t selfremote_send_mobile_viewport(
    SelfRemoteRuntime *rt,
    bool enabled,
    float canvas_width_pt,
    float canvas_height_pt,
    float device_pixel_ratio,
    uint32_t preferred_base_width,
    const char *device_kind,
    uint32_t target_window_id,
    int32_t font_zoom_delta,
    bool has_default_zoom_override,
    int32_t default_zoom_steps,
    uint32_t height_overflow_policy,
    bool defer_restore_until_disconnect,
    bool has_disconnect_grace_override,
    uint32_t disconnect_grace_secs,
    bool force_restore_all
);

/// Request Host to perform an app/window lifecycle action (Client -> Host).
/// `action`: 0=LAUNCH_OR_ACTIVATE, 1=NEW_WINDOW, 2=CLOSE_WINDOW, 3=QUIT_APP, 4=FORCE_QUIT_APP.
int32_t selfremote_send_app_action(
    SelfRemoteRuntime *rt,
    int32_t action,
    const char *bundle_id,
    uint32_t pid,
    uint32_t window_id
);

/// Send list of running apps/windows as JSON array (Host -> Client).
/// Format: [{"bundle_id":"com.tencent.xinWeChat","name":"WeChat","pid":123,"window_count":1}]
int32_t selfremote_send_app_list_json(
    SelfRemoteRuntime *rt,
    const char *apps_json
);

/// Request Host to start streaming a specific app/window (Client -> Host).
int32_t selfremote_start_remote_session(
    SelfRemoteRuntime *rt,
    const char *bundle_id,
    uint32_t window_id
);

/// Request Host to stop streaming a specific window (Client -> Host).
int32_t selfremote_stop_remote_session(
    SelfRemoteRuntime *rt,
    uint32_t window_id
);

/// Request Host to toggle physical display panel off/on during a verified physical LAN session (Client -> Host).
int32_t selfremote_send_host_screen_power_req(
    SelfRemoteRuntime *rt,
    bool screen_off
);

/// Report Host's physical display power capability, local authorization, LAN status, and active state (Host -> Client).
int32_t selfremote_send_host_screen_power_state(
    SelfRemoteRuntime *rt,
    bool supported,
    bool allowed_by_host,
    bool physical_lan,
    bool screen_off_active,
    const char *status_hint
);

/// Returns the compiled SelfRemote Core semantic version string (e.g. "0.7.0").
/// Caller must free with `selfremote_free_string`.
char *selfremote_get_core_version(void);

/// Free strings returned by SelfRemote FFI functions.
void selfremote_free_string(char *ptr);

/// Server of a program that was built for any server. Once, before the first runtime. 1 when accepted.
uint8_t selfremote_help_set_server(const char *url, const char *root);

/// Runtime of a help program: fresh number, nothing on disk, and no session without `selfremote_help_answer`.
SelfRemoteRuntime *selfremote_help_runtime_create(void);

/// For a restart: {"secret","number"}. Keep the secret protected and for one start only. Free the string.
char *selfremote_help_prepare_return(void);
/// Like `selfremote_help_runtime_create`, with the number from before the restart.
SelfRemoteRuntime *selfremote_help_runtime_return(const char *secret);

/// Chat, drawing, choice of a screen, restart, administrator rights and facts about the computer.
/// JSON as in crates/selfremote-core/src/assist.rs, arrives as the event {"type":"assist","assist":{...}}.
int32_t selfremote_send_assist_json(SelfRemoteRuntime *rt, const char *json);
/// Wakes a computer in this network. 0 when the packet was sent, nobody answers it.
int32_t selfremote_wake(const char *mac);

/* Name of this device for the other side. Call it before the runtime is created. */
void selfremote_help_set_device_name(const char *name);

/// Bits 0-1: 0 ready, 1 asking, 2 running, 3 over. Bit 2: control allowed. Bit 3: files open.
/// Bit 4: terminal open. Bit 6: files allowed. Bit 7: terminal allowed.
/// Bits 8-9: 0 connecting, 1 reachable, 2 offline, 3 refused. Bits 10-12: open question, 1 files, 2 terminal,
/// 3 facts about the computer, 4 restart, 5 administrator rights. Bit 13: facts allowed. Bit 14: administrator
/// rights allowed. Bits 32-63: request id.
uint64_t selfremote_help_status(SelfRemoteRuntime *rt);

/// `answer`: 0 no, 1 view only, 2 view and control. Returns 0 when it reached the open request.
int32_t selfremote_help_answer(SelfRemoteRuntime *rt, uint32_t request_id, uint8_t answer);

int32_t selfremote_help_set_control(SelfRemoteRuntime *rt, bool allowed);

/// `tool`: 1 files, 2 terminal. Yes only counts while that question is open, no also ends a permission.
int32_t selfremote_help_set_tool(SelfRemoteRuntime *rt, uint8_t tool, bool allowed);

/// The app answers `fs_req` events itself, with the folder the person picked.
void selfremote_help_leave_files_to_app(SelfRemoteRuntime *rt);
int32_t selfremote_help_files_answer(SelfRemoteRuntime *rt, const char *json);
/// Takes over `fd` in any case. Not on Windows.
int32_t selfremote_help_files_send(SelfRemoteRuntime *rt, uint64_t req_id, const char *transfer_id, const char *path, int32_t fd, uint64_t offset);

/// Pair with Android 11+ built-in Wireless Debugging (`adb pair`) on `host:pairing_port` using `pairing_code`.
/// Returns newly allocated JSON `{"ok":bool,"guid":"...","error":"..."}`; free with `selfremote_free_string`.
char *selfremote_adb_pair_json(
    const char *host,
    uint16_t pairing_port,
    const char *pairing_code
);

/// Connect to paired Wireless Debugging (`STLS` or plain TCP ADB) on `host:connect_port` and execute `shell_cmd`.
/// Returns newly allocated JSON `{"ok":bool,"output":"...","error":"..."}`; free with `selfremote_free_string`.
char *selfremote_adb_exec_shell_json(
    const char *host,
    uint16_t connect_port,
    const char *shell_cmd
);

#ifdef __cplusplus
}
#endif

#endif // SELFREMOTE_CORE_H
