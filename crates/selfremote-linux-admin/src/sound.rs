//! Plays the sound of the other computer: AAC from most programs, plain samples from some.
use std::ffi::{c_char, c_int, c_void};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::bridge::Sound;

const SAMPLES: u8 = 1;
const AAC: u8 = 3;
const SETTINGS_FLAG: u8 = 2;
const FRAMES: usize = 1024;
/// An AAC packet can hold twice the usual number.
const MOST_FRAMES: usize = 2048;
/// About a fifth of a second. More would run behind the picture.
const MOST_WAITING: usize = 10;
const RETRY: Duration = Duration::from_secs(2);

extern "C" {
    fn sr_sound_open(name: *const c_char, device: *const c_char, is_playing: c_int, rate: c_int, channels: c_int, block: c_int) -> *mut c_void;
    fn sr_sound_write(s: *mut c_void, data: *const u8, size: c_int) -> c_int;
    fn sr_sound_close(s: *mut c_void);
    fn sr_aac_decoder_open() -> *mut c_void;
    fn sr_aac_decoder_feed(a: *mut c_void, data: *const u8, size: c_int, channels: c_int, rate: c_int, out: *mut i16, capacity: c_int) -> c_int;
    fn sr_aac_decoder_close(a: *mut c_void);
}

struct Packet { data: Vec<u8>, codec: u8, kind: Kind }

#[derive(Clone, Copy, PartialEq)]
struct Kind { rate: u32, channels: u8 }

struct Speaker { raw: NonNull<c_void>, kind: Kind }
struct Unpacker(NonNull<c_void>);

impl Speaker {
    fn open(kind: Kind) -> Option<Self> {
        let block = (FRAMES * 2 * kind.channels as usize) as c_int;
        // SAFETY: the name is a valid text, no device means the usual one.
        let raw = unsafe { sr_sound_open(c"SelfRemote".as_ptr(), std::ptr::null(), 1, kind.rate as c_int, kind.channels.into(), block) };
        NonNull::new(raw).map(|raw| Self { raw, kind })
    }

    fn write(&mut self, samples: &[i16]) -> bool {
        // SAFETY: open, and the samples are valid during the call.
        unsafe { sr_sound_write(self.raw.as_ptr(), samples.as_ptr().cast(), size_of_val(samples) as c_int) == 0 }
    }
}

impl Drop for Speaker { fn drop(&mut self) { unsafe { sr_sound_close(self.raw.as_ptr()) } } }
impl Drop for Unpacker { fn drop(&mut self) { unsafe { sr_aac_decoder_close(self.0.as_ptr()) } } }

impl Unpacker {
    fn open() -> Option<Self> { NonNull::new(unsafe { sr_aac_decoder_open() }).map(Self) }

    fn unpack(&mut self, data: &[u8], kind: Kind) -> Option<Vec<i16>> {
        let mut out = vec![0i16; MOST_FRAMES * kind.channels as usize];
        // SAFETY: `out` has room for the announced number of frames.
        let frames = unsafe {
            sr_aac_decoder_feed(self.0.as_ptr(), data.as_ptr(), data.len() as c_int, kind.channels.into(), kind.rate as c_int, out.as_mut_ptr(), MOST_FRAMES as c_int)
        };
        out.truncate(usize::try_from(frames).ok()? * kind.channels as usize);
        Some(out)
    }
}

pub struct Player { packets: SyncSender<Packet>, is_on: Arc<AtomicBool> }

impl Player {
    /// `on_trouble`: there is no loudspeaker, for example. The picture goes on.
    pub fn start(on_trouble: impl Fn() + Send + 'static) -> Option<Self> {
        let (packets, receiver) = sync_channel(MOST_WAITING);
        let is_on = Arc::new(AtomicBool::new(true));
        let other = is_on.clone();
        std::thread::Builder::new().name("sound".into()).spawn(move || run(&receiver, &other, on_trouble)).ok()?;
        Some(Self { packets, is_on })
    }

    pub fn set(&self, is_on: bool) { self.is_on.store(is_on, Ordering::Relaxed); }

    /// Any thread, never waits. What does not fit is left out.
    pub fn play(&self, sound: &Sound) {
        let is_good = sound.flags & SETTINGS_FLAG == 0 && (8_000..=192_000).contains(&sound.rate) && (1..=2).contains(&sound.channels);
        if is_good && self.is_on.load(Ordering::Relaxed) {
            let _ = self.packets.try_send(Packet { data: sound.data.to_vec(), codec: sound.codec, kind: Kind { rate: sound.rate, channels: sound.channels } });
        }
    }
}

fn run(packets: &Receiver<Packet>, is_on: &AtomicBool, on_trouble: impl Fn()) {
    let (mut speaker, mut unpacker, mut failed) = (None::<Speaker>, None::<Unpacker>, None::<Instant>);
    while let Ok(packet) = packets.recv() {
        if !is_on.load(Ordering::Relaxed) {
            speaker = None;
            continue;
        }
        if speaker.as_ref().is_none_or(|s| s.kind != packet.kind) {
            if failed.is_some_and(|at| at.elapsed() < RETRY) {
                continue;
            }
            (speaker, unpacker) = (Speaker::open(packet.kind), None);
            failed = speaker.is_none().then(Instant::now);
            if failed.is_some() { on_trouble(); }
        }
        let samples = match packet.codec {
            AAC => {
                if unpacker.is_none() { unpacker = Unpacker::open(); }
                unpacker.as_mut().and_then(|u| u.unpack(&packet.data, packet.kind))
            }
            SAMPLES => Some(plain(&packet.data, packet.kind.channels)),
            _ => None,
        };
        // Headphones came or went: the next packet starts anew.
        if samples.filter(|s| !s.is_empty()).is_some_and(|s| !speaker.as_mut().is_some_and(|speaker| speaker.write(&s))) {
            speaker = None;
        }
    }
}

/// 16 bits, little endian. Half a sample at the end is left out.
fn plain(data: &[u8], channels: u8) -> Vec<i16> {
    data.chunks_exact(2 * channels as usize).flat_map(|f| f.chunks_exact(2)).map(|b| i16::from_le_bytes([b[0], b[1]])).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpacks_samples_and_refuses_nonsense() {
        assert_eq!(plain(&[1, 0, 255, 255, 7], 2), [1, -1]);
        let mut unpacker = Unpacker::open().unwrap();
        let kind = Kind { rate: 48_000, channels: 2 };
        for data in [&[1u8; 50][..], &[0xFF, 0xF1, 0x4C, 0x80, 1, 0x1F, 0xFC], &[0xFF; 200]] {
            assert!(unpacker.unpack(data, kind).is_none_or(|samples| samples.is_empty()));
        }
    }
}
