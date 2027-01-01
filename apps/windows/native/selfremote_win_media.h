#pragma once

#include <stddef.h>
#include <stdint.h>

#ifdef _WIN32
#define SELFREMOTE_MEDIA_API __declspec(dllexport)
#else
#define SELFREMOTE_MEDIA_API
#endif

#ifdef __cplusplus
extern "C" {
#endif

typedef struct SelfRemoteWinEncoder SelfRemoteWinEncoder;
typedef struct SelfRemoteWinDecoder SelfRemoteWinDecoder;
typedef struct SelfRemoteDxgiCapturer SelfRemoteDxgiCapturer;
typedef struct SelfRemoteWinAacEncoder SelfRemoteWinAacEncoder;
typedef struct SelfRemoteWinAacDecoder SelfRemoteWinAacDecoder;
typedef struct SelfRemoteWasapiLoopback SelfRemoteWasapiLoopback;
typedef struct SelfRemoteWaveOutPlayer SelfRemoteWaveOutPlayer;

/// Initialize Media Foundation for the current process. Safe to call multiple times.
SELFREMOTE_MEDIA_API int32_t selfremote_media_startup(void);

/// Create a low-latency H.264 (codec=1) or HEVC (codec=2, auto-falls back to H.264 if unavailable) encoder.
/// Writes the actual negotiated codec (1=H.264, 2=HEVC) into `*out_actual_codec` and hardware flag into `*out_is_hw`.
SELFREMOTE_MEDIA_API SelfRemoteWinEncoder *selfremote_encoder_create(
    int32_t width,
    int32_t height,
    int32_t fps,
    int32_t bitrate_bps,
    uint8_t preferred_codec,
    uint8_t *out_actual_codec,
    uint8_t *out_is_hw
);

SELFREMOTE_MEDIA_API void selfremote_encoder_destroy(SelfRemoteWinEncoder *enc);

SELFREMOTE_MEDIA_API void selfremote_encoder_force_keyframe(SelfRemoteWinEncoder *enc);

SELFREMOTE_MEDIA_API int32_t selfremote_encoder_set_bitrate(SelfRemoteWinEncoder *enc, int32_t bitrate_bps, int32_t fps);

/// Encode a top-down BGRA32 frame into Annex-B NALUs.
/// Returns number of bytes written to `out_buf` (>0 if a frame was emitted, 0 if no output, <0 on error).
/// Sets `*out_is_keyframe = 1` when the emitted Annex-B packet is an IDR keyframe (with SPS/PPS prepended).
SELFREMOTE_MEDIA_API int32_t selfremote_encoder_encode_bgra(
    SelfRemoteWinEncoder *enc,
    const uint8_t *bgra_data,
    int32_t bgra_stride,
    uint64_t timestamp_us,
    uint8_t *out_buf,
    int32_t out_buf_capacity,
    uint8_t *out_is_keyframe
);

// 1 when the encoder may get the next picture while it still works on the last one.
SELFREMOTE_MEDIA_API int32_t selfremote_encoder_can_overlap(SelfRemoteWinEncoder *enc);

// Hands a picture over without waiting for the result. 1 = taken, 0 = not within max_wait_ms, collect a finished
// one first, below 0 = error.
SELFREMOTE_MEDIA_API int32_t selfremote_encoder_submit_bgra(
    SelfRemoteWinEncoder *enc,
    const uint8_t *bgra_data,
    int32_t bgra_stride,
    uint64_t timestamp_us,
    int32_t max_wait_ms
);

// Fetches the oldest finished picture. Returns its size, 0 when none was finished within max_wait_ms.
SELFREMOTE_MEDIA_API int32_t selfremote_encoder_collect(
    SelfRemoteWinEncoder *enc,
    int32_t max_wait_ms,
    uint8_t *out_buf,
    int32_t out_buf_capacity,
    uint64_t *out_timestamp_us,
    uint8_t *out_is_keyframe
);

/// Create a low-latency Annex-B H.264 (codec=1) or HEVC (codec=2) decoder.
SELFREMOTE_MEDIA_API SelfRemoteWinDecoder *selfremote_decoder_create(uint8_t codec);

SELFREMOTE_MEDIA_API void selfremote_decoder_destroy(SelfRemoteWinDecoder *dec);

/// Feed an Annex-B packet into the decoder and convert the latest decoded frame to top-down BGRA32.
/// If `out_bgra` is NULL or `out_capacity` cannot hold `out_bgra_stride * height`, still decodes and populates
/// `*out_width` and `*out_height` and returns 2 (caller should resize buffer and call `selfremote_decoder_copy_last_bgra`
/// without resubmitting the packet).
/// Returns:
///   1 = frame decoded and written to `out_bgra`
///   2 = frame decoded, buffer resize needed (`*out_width` / `*out_height` updated)
///   0 = packet accepted, more data needed (e.g. parameter sets only)
///  <0 = decode error
SELFREMOTE_MEDIA_API int32_t selfremote_decoder_decode_annexb(
    SelfRemoteWinDecoder *dec,
    const uint8_t *annexb_data,
    int32_t annexb_len,
    uint64_t timestamp_us,
    uint8_t *out_bgra,
    int32_t out_bgra_stride,
    int32_t out_capacity,
    int32_t *out_width,
    int32_t *out_height
);

/// Copy the most recently decoded frame (from D3D11 staging surface or software NV12 buffer) into `out_bgra`
/// right after `selfremote_decoder_decode_annexb` returns 1 or 2.
SELFREMOTE_MEDIA_API int32_t selfremote_decoder_copy_last_bgra(
    SelfRemoteWinDecoder *dec,
    uint8_t *out_bgra,
    int32_t out_bgra_stride,
    int32_t out_capacity
);

/// Stage breakdown (milliseconds) of the most recent `selfremote_decoder_decode_annexb` (+ `copy_last_bgra`) call.
/// Any output pointer may be NULL.
SELFREMOTE_MEDIA_API void selfremote_decoder_get_last_timing(
    SelfRemoteWinDecoder *dec,
    double *out_mft_ms,
    double *out_nv12_copy_ms,
    double *out_convert_ms,
    int32_t *out_convert_used_avx2,
    int32_t *out_full_range
);

/// Hardware-decode state of the most recent `selfremote_decoder_decode_annexb` call.
/// `out_fallback_reason` receives a short ASCII reason whenever software decoding was used.
SELFREMOTE_MEDIA_API void selfremote_decoder_get_last_hw_info(
    SelfRemoteWinDecoder *dec,
    int32_t *out_used_hw,
    double *out_hw_decode_ms,
    double *out_hw_readback_ms,
    char *out_fallback_reason,
    int32_t reason_capacity
);

/// Configure decoder hardware mode: 0 = software only, 1 = D3D11VA MFT with software fallback (default), 2 = force D3D11VA.
SELFREMOTE_MEDIA_API void selfremote_decoder_set_hw_mode(SelfRemoteWinDecoder *dec, int32_t mode);

/// Configure NV12->BGRA conversion path for A/B diagnostics: 0 = auto (AVX2 when supported), 1 = force scalar, 2 = force AVX2.
SELFREMOTE_MEDIA_API void selfremote_media_set_convert_mode(int32_t mode);

SELFREMOTE_MEDIA_API int32_t selfremote_media_get_convert_mode(void);

/// Capture a single Win32 HWND's private DWM surface (`PrintWindow` with `PW_RENDERFULLCONTENT`) scaled into
/// an even-sized `dst_width x dst_height` top-down BGRA32 buffer, computing a fast pixel-change hash.
/// Returns 1 on success, 0 if window invalid/minimized/temporarily busy (caller keeps last frame), <0 on error.
SELFREMOTE_MEDIA_API int32_t selfremote_capture_hwnd_bgra(
    void *hwnd,
    int32_t dst_width,
    int32_t dst_height,
    uint8_t *out_bgra,
    int32_t out_stride,
    uint64_t *out_frame_hash
);

/// Create a DXGI Desktop Duplication capturer (with automatic GDI BitBlt fallback) for the primary monitor.
SELFREMOTE_MEDIA_API SelfRemoteDxgiCapturer *selfremote_dxgi_capturer_create(int32_t *out_screen_w, int32_t *out_screen_h);

/// The same for the monitor whose upper left corner is at (left, top). (0, 0) is always the primary one.
/// When that monitor is gone, the primary one is captured.
SELFREMOTE_MEDIA_API SelfRemoteDxgiCapturer *selfremote_dxgi_capturer_create_at(
    int32_t left, int32_t top, int32_t *out_screen_w, int32_t *out_screen_h);

SELFREMOTE_MEDIA_API void selfremote_dxgi_capturer_destroy(SelfRemoteDxgiCapturer *cap);

/// Capture the desktop scaled into `dst_width x dst_height` top-down BGRA32.
/// Returns 1 on frame captured, 0 on unchanged/timeout, -10 on secure desktop access denied, <0 on error.
SELFREMOTE_MEDIA_API int32_t selfremote_dxgi_capturer_grab_bgra(
    SelfRemoteDxgiCapturer *cap,
    int32_t dst_width,
    int32_t dst_height,
    uint8_t *out_bgra,
    int32_t out_stride,
    uint64_t *out_frame_hash
);

/// Attach the calling thread (which must own no windows or hooks) to the currently active input desktop
/// (e.g. `Default`, `Winlogon`, `Screen-saver`).
/// Returns:
///   2  = switched calling thread to a different input desktop
///   1  = calling thread is already attached to the active input desktop
///  -5  = ERROR_ACCESS_DENIED (secure desktop active, caller lacks NT AUTHORITY\SYSTEM privilege)
///  -2  = SetThreadDesktop failed (e.g. ERROR_BUSY)
///  -1  = OpenInputDesktop failed for another reason
SELFREMOTE_MEDIA_API int32_t selfremote_sync_thread_to_input_desktop(
    char *out_name_utf8,
    int32_t name_cap
);

/// Non-mutating probe of the active input desktop (safe from any thread including UI threads).
/// Returns:
///   0  = normal `Default` desktop active
///   1  = non-default/secure desktop active and accessible (e.g. `Winlogon` as SYSTEM)
///   2  = secure desktop active and inaccessible (ERROR_ACCESS_DENIED)
///  -1  = probe failed
SELFREMOTE_MEDIA_API int32_t selfremote_get_input_desktop_state(
    char *out_name_utf8,
    int32_t name_cap
);

// ============================================================================
// Remote Audio (AAC-LC Codec + WASAPI Loopback + Host Auto-Mute + WaveOut)
// ============================================================================

SELFREMOTE_MEDIA_API SelfRemoteWinAacEncoder *selfremote_aac_encoder_create(
    int32_t sample_rate,
    int32_t channels,
    int32_t bitrate_bps
);

SELFREMOTE_MEDIA_API void selfremote_aac_encoder_destroy(SelfRemoteWinAacEncoder *enc);

/// Encode interleaved S16LE PCM frames (`frame_count` frames, typically 1024) into raw AAC-LC access unit (no ADTS).
/// Returns bytes written (>0), 0 if buffered, <0 on error.
SELFREMOTE_MEDIA_API int32_t selfremote_aac_encoder_encode_pcm16(
    SelfRemoteWinAacEncoder *enc,
    const int16_t *pcm_samples,
    int32_t frame_count,
    uint64_t timestamp_us,
    uint8_t *out_aac,
    int32_t out_capacity
);

SELFREMOTE_MEDIA_API SelfRemoteWinAacDecoder *selfremote_aac_decoder_create(
    int32_t sample_rate,
    int32_t channels
);

SELFREMOTE_MEDIA_API void selfremote_aac_decoder_destroy(SelfRemoteWinAacDecoder *dec);

/// Decode a raw AAC-LC access unit into interleaved S16LE PCM samples.
/// Returns total `int16_t` samples written (`frames * channels`), 0 if buffered, <0 on error.
SELFREMOTE_MEDIA_API int32_t selfremote_aac_decoder_decode_pcm16(
    SelfRemoteWinAacDecoder *dec,
    const uint8_t *aac_data,
    int32_t aac_len,
    uint64_t timestamp_us,
    int16_t *out_pcm16,
    int32_t max_samples
);

/// Start 48,000 Hz stereo S16LE WASAPI loopback capture on the default output endpoint,
/// optionally muting the Host's physical speakers while preserving loopback audio capture.
SELFREMOTE_MEDIA_API SelfRemoteWasapiLoopback *selfremote_wasapi_loopback_create(uint8_t mute_host_speakers);

SELFREMOTE_MEDIA_API void selfremote_wasapi_loopback_set_mute_host(
    SelfRemoteWasapiLoopback *cap,
    uint8_t mute_host_speakers
);

/// Drain up to `max_frames` stereo frames (each frame = 2 x int16_t) into `out_pcm16`.
/// Returns number of stereo frames read (>=0), or <0 if endpoint invalidated.
SELFREMOTE_MEDIA_API int32_t selfremote_wasapi_loopback_read_pcm16(
    SelfRemoteWasapiLoopback *cap,
    int16_t *out_pcm16,
    int32_t max_frames
);

/// Start the microphone the person uses for calls: 16,000 Hz, both channels alike, with the echo
/// cancellation of Windows. Read and destroy it like a loopback. Null without a usable microphone.
SELFREMOTE_MEDIA_API SelfRemoteWasapiLoopback *selfremote_wasapi_microphone_create(void);

SELFREMOTE_MEDIA_API void selfremote_wasapi_loopback_destroy(SelfRemoteWasapiLoopback *cap);

SELFREMOTE_MEDIA_API SelfRemoteWaveOutPlayer *selfremote_waveout_create(int32_t sample_rate, int32_t channels);

SELFREMOTE_MEDIA_API int32_t selfremote_waveout_submit_pcm16(
    SelfRemoteWaveOutPlayer *player,
    const int16_t *pcm_samples,
    int32_t sample_count
);

SELFREMOTE_MEDIA_API void selfremote_waveout_reset(SelfRemoteWaveOutPlayer *player);

SELFREMOTE_MEDIA_API void selfremote_waveout_destroy(SelfRemoteWaveOutPlayer *player);

#ifdef __cplusplus
}
#endif
