//! The sound of the computer for the other side. It always stays on for the person in front of it.
use std::ffi::{c_char, c_int, CString};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::bridge::Bridge;
use crate::encoder::Aac;
use crate::log::{self, Problem};
use crate::voice::Heard;

const RATE: u32 = 48_000;
const CHANNELS: u8 = 2;
const BITRATE: u32 = 128_000;
const WAIT_US: c_int = 20_000;
const RETRY: Duration = Duration::from_secs(3);
const NAP: Duration = Duration::from_millis(50);
/// So many quiet parts are still sent, then nothing until there is sound again.
const QUIET_PARTS: u32 = 20;

extern "C" {
    fn sr_sound_open(name: *const c_char, device: *const c_char, playing: c_int, rate: c_int, channels: c_int, block: c_int) -> *mut u8;
    fn sr_sound_read(s: *mut u8, out: *mut u8, capacity: c_int, timeout_us: c_int) -> c_int;
    fn sr_sound_write(s: *mut u8, data: *const u8, size: c_int) -> c_int;
    fn sr_sound_close(s: *mut u8);
}

/// One recording or playing device.
pub struct Device(*mut u8);

impl Device {
    /// `source`: None for the usual microphone.
    pub fn record(source: Option<&str>, rate: u32, channels: u8, block: usize) -> Option<Self> {
        Self::open(source, false, rate, channels, block)
    }

    pub fn play(rate: u32, block: usize) -> Option<Self> {
        Self::open(None, true, rate, 1, block)
    }

    fn open(device: Option<&str>, is_playing: bool, rate: u32, channels: u8, block: usize) -> Option<Self> {
        let device = device.map(|d| CString::new(d).unwrap_or_default());
        // SAFETY: the texts are valid during the call, NULL is checked.
        let raw = unsafe {
            sr_sound_open(c"SelfRemote".as_ptr(), device.as_ref().map_or(std::ptr::null(), |d| d.as_ptr()), is_playing.into(),
                rate as c_int, channels.into(), block as c_int)
        };
        (!raw.is_null()).then_some(Self(raw))
    }

    /// Adds what has arrived to `out`. False when the device is gone.
    pub fn read(&mut self, out: &mut Vec<i16>) -> bool {
        let mut bytes = [0u8; 16 * 1024];
        // SAFETY: raw is valid until Drop, the size is that of the buffer.
        let size = unsafe { sr_sound_read(self.0, bytes.as_mut_ptr(), bytes.len() as c_int, WAIT_US) };
        out.extend(bytes[..size.max(0) as usize].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])));
        size >= 0
    }

    pub fn write(&mut self, samples: &[i16]) -> bool {
        let bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        // SAFETY: as above.
        unsafe { sr_sound_write(self.0, bytes.as_ptr(), bytes.len() as c_int) == 0 }
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: the only owner.
        unsafe { sr_sound_close(self.0) };
    }
}

pub struct ComputerSound { is_over: Arc<AtomicBool>, is_wanted: Arc<AtomicBool>, thread: Option<JoinHandle<()>> }

impl ComputerSound {
    pub fn start(bridge: Arc<Bridge>, heard: Arc<Heard>, is_wanted: bool) -> Self {
        let (is_over, is_wanted) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(is_wanted)));
        let (over, wanted) = (is_over.clone(), is_wanted.clone());
        let thread = std::thread::Builder::new().name("sound".into()).spawn(move || run(&bridge, &heard, &over, &wanted));
        Self { is_over, is_wanted, thread: thread.ok() }
    }

    pub fn set_wanted(&self, is_wanted: bool) {
        self.is_wanted.store(is_wanted, Ordering::Release);
    }
}

impl Drop for ComputerSound {
    fn drop(&mut self) {
        self.is_over.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run(bridge: &Bridge, heard: &Heard, is_over: &AtomicBool, is_wanted: &AtomicBool) {
    let begin = Instant::now();
    let mut next_try = begin;
    while !is_over.load(Ordering::Acquire) {
        if is_wanted.load(Ordering::Acquire) && Instant::now() >= next_try {
            record(bridge, heard, begin, || is_over.load(Ordering::Acquire) || !is_wanted.load(Ordering::Acquire));
            next_try = Instant::now() + RETRY;
        }
        std::thread::sleep(NAP);
    }
}

/// Returns when it should end or the device is gone.
fn record(bridge: &Bridge, heard: &Heard, begin: Instant, should_end: impl Fn() -> bool) {
    let part = Aac::FRAMES * usize::from(CHANNELS);
    let Some(mut device) = Device::record(Some("@DEFAULT_MONITOR@"), RATE, CHANNELS, part * 2) else { return log::problem(Problem::Sound, 1) };
    let Some(mut encoder) = Aac::open(RATE, CHANNELS, BITRATE) else { return log::problem(Problem::Sound, 2) };
    let (mut waiting, mut quiet) = (Vec::with_capacity(part * 4), QUIET_PARTS);
    while !should_end() && device.read(&mut waiting) {
        while waiting.len() >= part {
            let samples: Vec<i16> = waiting.drain(..part).collect();
            quiet = if samples.iter().any(|s| *s != 0) { 0 } else { quiet.saturating_add(1) };
            // The other person would hear the own voice again.
            if quiet >= QUIET_PARTS || heard.is_speaking() {
                continue;
            }
            if let Some(packet) = encoder.encode(&samples) {
                bridge.send_sound(CHANNELS, RATE, begin.elapsed().as_micros() as u64, packet);
            }
        }
    }
}
