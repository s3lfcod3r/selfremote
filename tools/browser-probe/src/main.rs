//! Host for trying the browser client: a generated moving picture instead of a
//! real screen, a throwaway root key instead of the real one.
//!
//!   selfremote-browser-probe <relay url> <folder> [size] [fps] [kbit/s]
//!
//! Writes `<folder>/probe.json` with everything the test page needs: a valid
//! certificate, and one from a wrong root key that has to be refused.
use iroh::{endpoint::presets, Endpoint, RelayConfig, RelayMap, RelayMode, RelayUrl, SecretKey};
use selfremote_core::{
    consent::{ConsentGate, Permission, Phase},
    identity::DeviceIdentity,
    protocol::{pb::{control_envelope::Payload, ControlEnvelope}, VideoCodec, VideoFrame, VIDEO_FLAG_KEYFRAME},
    transport::{accept_iroh_session, init_crypto, PeerSession},
    wan::{wan_quic_config, PinRateLimiter, ALPN_SELFREMOTE},
};
use std::{
    io::Read,
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, UNIX_EPOCH},
};
use tokio::runtime::Runtime;

const WRONG_ROOT: [u8; 32] = [8; 32];
const NAL_KEYFRAME: u8 = 5;
/// The browser only shows the window it asked for.
const WHOLE_SCREEN: u32 = 2_147_483_392;
const NAL_DELIMITER: u8 = 9;

fn now_us() -> u64 {
    UNIX_EPOCH.elapsed().unwrap().as_micros() as u64
}

fn certificate(root: [u8; 32], device: &SecretKey) -> String {
    let expires_ms = now_us() / 1000 + 6 * 60 * 60 * 1000;
    selfremote_core::admin::issue_cert(&SecretKey::from_bytes(&root), &device.public(), expires_ms)
}

/// `PROBE_ROOT` (64 hex characters) or the root of `worker/test/relay-dev.js`.
fn root() -> [u8; 32] {
    let Ok(text) = std::env::var("PROBE_ROOT") else {
        return [7; 32];
    };
    let byte = |i: usize| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).expect("hex");
    std::array::from_fn(byte)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Splits an H.264 byte stream into pictures at the access unit delimiters.
struct Pictures<R> {
    from: R,
    buf: Vec<u8>,
}

impl<R: Read> Iterator for Pictures<R> {
    type Item = Vec<u8>;
    fn next(&mut self) -> Option<Vec<u8>> {
        let mut searched = 4;
        let mut chunk = [0u8; 65536];
        loop {
            let delimiter = |w: &[u8]| w[..3] == [0, 0, 1] && w[3] & 0x1f == NAL_DELIMITER;
            if let Some(at) = self
                .buf
                .get(searched..)
                .and_then(|b| b.windows(4).position(delimiter))
            {
                let mut cut = searched + at;
                if self.buf[cut - 1] == 0 {
                    cut -= 1;
                }
                let rest = self.buf.split_off(cut);
                return Some(std::mem::replace(&mut self.buf, rest));
            }
            searched = self.buf.len().saturating_sub(3).max(4);
            let n = self.from.read(&mut chunk).ok().filter(|n| *n > 0)?;
            self.buf.extend_from_slice(&chunk[..n]);
        }
    }
}

fn is_keyframe(picture: &[u8]) -> bool {
    picture
        .windows(4)
        .any(|w| w[..3] == [0, 0, 1] && w[3] & 0x1f == NAL_KEYFRAME)
}

fn stream(
    rt: &Runtime,
    host: &Arc<PeerSession>,
    over: &AtomicBool,
    size: &str,
    fps: &str,
    kbps: &str,
) {
    let source = format!("testsrc2=size={size}:rate={fps}");
    let rate = format!("{kbps}k");
    let mut ffmpeg = Command::new("ffmpeg")
        .args([
            "-v", "error", "-re", "-f", "lavfi", "-i", &source, "-pix_fmt", "yuv420p",
        ])
        .args([
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-tune",
            "zerolatency",
            "-bf",
            "0",
        ])
        .args([
            "-g", fps, "-b:v", &rate, "-maxrate", &rate, "-bufsize", &rate,
        ])
        .args([
            "-x264-params",
            "aud=1:slices=1",
            "-flush_packets",
            "1",
            "-f",
            "h264",
            "-",
        ])
        .stdout(Stdio::piped())
        .spawn()
        .expect("ffmpeg starts");
    let (width, height) = size.split_once('x').expect("size like 1920x1080");
    let pictures = Pictures {
        from: ffmpeg.stdout.take().unwrap(),
        buf: Vec::new(),
    };
    let (mut sent, mut refused, mut needs_key) = (0u32, 0u32, true);
    for picture in pictures {
        if over.load(Ordering::Relaxed) {
            break;
        }
        let key = is_keyframe(&picture);
        if needs_key && !key {
            continue;
        }
        let frame = VideoFrame {
            codec: VideoCodec::H264,
            flags: if key { VIDEO_FLAG_KEYFRAME } else { 0 },
            window_id: WHOLE_SCREEN,
            timestamp_us: now_us(),
            width: width.parse().unwrap(),
            height: height.parse().unwrap(),
            payload: picture.into(),
        };
        needs_key = host.submit_video_frame_realtime(rt, &frame) != 0;
        refused += u32::from(needs_key);
        sent += 1;
        if sent % 150 == 0 {
            let link = host.link_telemetry();
            println!(
                "sent={sent} refused={refused} direct={} link={link:?}",
                host.is_webrtc_p2p_active()
            );
        }
    }
    let _ = ffmpeg.kill();
    let _ = ffmpeg.wait();
    println!("session over, sent={sent} refused={refused}");
}

/// The person in front of the test host: allows every request after a moment.
async fn allow(gate: Arc<ConsentGate>) {
    while gate.status().phase != Phase::Asking {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let allowed = gate.answer(gate.status().request_id, Some(Permission::Control));
    println!("asked for permission, allowed={allowed}");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let relay: RelayUrl = args[1].parse().expect("relay url");
    let option = |i: usize, default: &str| args.get(i).cloned().unwrap_or_else(|| default.into());
    let (size, fps, kbps) = (option(3, "1920x1080"), option(4, "30"), option(5, "6000"));

    init_crypto();
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let mut id = DeviceIdentity::ephemeral("probe-host").unwrap();
    id.admin_root = SecretKey::from_bytes(&root()).public();
    id.admin_cert.clear();
    // Terminal of this computer and the files of one folder, only on request.
    id.remote_files_root = std::env::var("PROBE_FILES").unwrap_or_default();
    let tools = !id.remote_files_root.is_empty();
    (id.allow_remote_files, id.allow_remote_terminal) = (tools, tools);
    let endpoint = rt.block_on(async {
        Endpoint::builder(presets::Minimal)
            .clear_address_lookup()
            .clear_ip_transports()
            .secret_key(id.iroh_secret.clone())
            .alpns(vec![ALPN_SELFREMOTE.to_vec()])
            .transport_config(wan_quic_config().unwrap())
            .relay_mode(RelayMode::Custom(RelayMap::from_iter([RelayConfig::new(
                relay.clone(),
                None,
            )])))
            .bind()
            .await
            .unwrap()
    });
    rt.block_on(async { tokio::time::timeout(Duration::from_secs(12), endpoint.online()).await })
        .expect("relay reachable");

    let browser = DeviceIdentity::ephemeral("probe-browser")
        .unwrap()
        .iroh_secret;
    let config = format!(
        r#"{{"endpoint_id":"{}","relay_url":"{relay}","secret_key_hex":"{}","cert":"{}","wrong_cert":"{}","host_secret_hex":"{}"}}"#,
        endpoint.id(),
        hex(&browser.to_bytes()),
        certificate(root(), &browser),
        certificate(WRONG_ROOT, &browser),
        hex(&id.iroh_secret.to_bytes()),
    );
    std::fs::write(format!("{}/probe.json", args[2]), config).expect("probe.json");
    println!("ready");

    let limiter = PinRateLimiter::default();
    let mut gate = ConsentGate::new();
    loop {
        // After a broken line the session waits for the same browser.
        let is_waiting = gate.status().interrupted;
        if !is_waiting {
            gate = ConsentGate::new();
        }
        println!("waiting for the same browser: {is_waiting}");
        id.consent = Some(Arc::clone(&gate));
        let person = rt.spawn(allow(Arc::clone(&gate)));
        let accepted = rt.block_on(accept_iroh_session(&endpoint, &id, &limiter));
        person.abort();
        let (host, mut channels, ..) = match accepted {
            Ok(accepted) => accepted,
            Err(e) => {
                println!("refused: {e}");
                continue;
            }
        };
        let over = Arc::new(AtomicBool::new(false));
        let left = Arc::clone(&over);
        let talking = Arc::clone(&host);
        rt.spawn(async move {
            let mut moves = 0;
            while let Some(message) = channels.control_rx.recv().await {
                match message.payload {
                    Some(Payload::MouseEvent(m)) if m.r#type == 0 => moves += 1,
                    Some(Payload::WebrtcSignal(_)) | None => {}
                    // The person on this side ends the session.
                    Some(Payload::TextCommit(t)) if t.text == "ende" => talking.close(),
                    // Everything said in the browser comes back.
                    Some(Payload::Voice(voice)) => {
                        let echo = ControlEnvelope { seq: message.seq, payload: Some(Payload::Voice(voice)) };
                        let _ = talking.try_send_control(&echo);
                    }
                    Some(other) => println!("input moves={moves} {other:?}"),
                }
            }
            left.store(true, Ordering::Relaxed);
        });
        stream(&rt, &host, &over, &size, &fps, &kbps);
        host.close();
    }
}
