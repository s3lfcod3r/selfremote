//! Lets the two people talk. The microphone is off until the person in front of this computer
//! switches it on; the other side has no way to do that.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use base64::Engine;

use crate::bridge::Bridge;
use crate::sound::Device;
use crate::stream::lock;

const RATE: u32 = 16_000;
const PART: usize = 640; // 40 milliseconds
const MOST: usize = PART * 3;
const QUIET_LEVEL: u16 = 200; // of 32,768
const QUIET_PARTS_KEPT: u32 = 15; // pauses between words belong to the speech
const CAN_TALK: u32 = 1;
const IS_TALKING: u32 = 2;
const SPOKEN_TO_FOR: Duration = Duration::from_secs(8);
const PAUSE: Duration = Duration::from_millis(300);
/// The loudspeaker is given back after that.
const PLAYER_IDLE: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum VoiceState { #[default] Quiet, SpokenTo, On, Missing }

/// When the other person was heard last.
#[derive(Default)]
pub struct Heard(Mutex<Option<Instant>>);

impl Heard {
    fn within(&self, time: Duration) -> bool {
        lock(&self.0).is_some_and(|at| at.elapsed() < time)
    }

    pub fn is_speaking(&self) -> bool {
        self.within(PAUSE)
    }
}

pub struct Voice {
    bridge: Arc<Bridge>,
    pub heard: Arc<Heard>,
    player: Sender<Vec<i16>>,
    microphone: Option<(Arc<AtomicBool>, JoinHandle<()>)>,
    is_missing: Arc<AtomicBool>,
}

impl Voice {
    pub fn new(bridge: Arc<Bridge>) -> Self {
        bridge.set_voice_state(CAN_TALK);
        let (player, parts) = channel::<Vec<i16>>();
        std::thread::spawn(move || while let Ok(first) = parts.recv() {
            let Some(mut device) = Device::play(RATE, PART * 2) else {
                crate::log::problem(crate::log::Problem::Sound, 3);
                continue;
            };
            device.write(&first);
            loop {
                match parts.recv_timeout(PLAYER_IDLE) {
                    Ok(part) => if !device.write(&part) { break },
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        });
        Self { bridge, heard: Arc::default(), player, microphone: None, is_missing: Arc::default() }
    }

    pub fn state(&self) -> VoiceState {
        if self.is_missing.load(Ordering::Acquire) {
            VoiceState::Missing
        } else if self.microphone.is_some() {
            VoiceState::On
        } else if self.heard.within(SPOKEN_TO_FOR) {
            VoiceState::SpokenTo
        } else {
            VoiceState::Quiet
        }
    }

    /// Only for the switch in the window.
    pub fn set_microphone(&mut self, is_on: bool) {
        self.stop_microphone();
        if !is_on {
            return;
        }
        let is_over = Arc::new(AtomicBool::new(false));
        let (bridge, over, missing) = (self.bridge.clone(), is_over.clone(), self.is_missing.clone());
        let thread = std::thread::spawn(move || {
            if !read_microphone(&bridge, &over) {
                crate::log::problem(crate::log::Problem::Microphone, 0);
                missing.store(true, Ordering::Release);
                bridge.set_voice_state(CAN_TALK);
            }
        });
        self.microphone = Some((is_over, thread));
    }

    fn stop_microphone(&mut self) {
        if let Some((is_over, thread)) = self.microphone.take() {
            is_over.store(true, Ordering::Release);
            // Nothing may be sent any more once the switch is off.
            let _ = thread.join();
            self.bridge.set_voice_state(CAN_TALK);
        }
        self.is_missing.store(false, Ordering::Release);
    }

    /// What the other person says.
    pub fn play(&self, base64: &str) {
        let Ok(data) = base64::engine::general_purpose::STANDARD.decode(base64) else { return };
        if data.is_empty() || data.len() > MOST {
            return;
        }
        *lock(&self.heard.0) = Some(Instant::now());
        let _ = self.player.send(data.into_iter().map(decode).collect());
    }
}

impl Drop for Voice {
    fn drop(&mut self) {
        self.stop_microphone();
    }
}

/// False when there is no microphone or it was unplugged.
fn read_microphone(bridge: &Bridge, is_over: &AtomicBool) -> bool {
    let Some(mut device) = Device::record(None, RATE, 1, PART * 2) else { return false };
    if is_over.load(Ordering::Acquire) {
        return true;
    }
    bridge.set_voice_state(IS_TALKING);
    let (mut waiting, mut quiet) = (Vec::with_capacity(PART * 4), QUIET_PARTS_KEPT);
    while !is_over.load(Ordering::Acquire) {
        if !device.read(&mut waiting) {
            return false;
        }
        while waiting.len() >= PART {
            let samples: Vec<i16> = waiting.drain(..PART).collect();
            let is_loud = samples.iter().any(|s| s.unsigned_abs() > QUIET_LEVEL);
            quiet = if is_loud { 0 } else { quiet.saturating_add(1) };
            if quiet < QUIET_PARTS_KEPT && !is_over.load(Ordering::Acquire) {
                bridge.send_voice(&samples.into_iter().map(encode).collect::<Vec<u8>>());
            }
        }
    }
    true
}

// G.711 mu-law: speech in one byte per sample.
const BIAS: i32 = 0x84;
const LOUDEST: i32 = 32_635;

fn encode(sample: i16) -> u8 {
    let size = i32::from(sample).abs().min(LOUDEST) + BIAS;
    let exponent = size.ilog2() as i32 - 7;
    !((if sample < 0 { 0x80 } else { 0 }) | (exponent << 4) as u8 | ((size >> (exponent + 3)) & 0x0F) as u8)
}

fn decode(value: u8) -> i16 {
    let bits = i32::from(!value);
    let size = ((((bits & 0x0F) << 3) + BIAS) << ((bits >> 4) & 7)) - BIAS;
    (if bits & 0x80 != 0 { -size } else { size }) as i16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speech_survives_the_trip() {
        for sample in [0i16, 5, -5, 900, -900, 20_000, -20_000, i16::MAX, i16::MIN] {
            let back = i32::from(decode(encode(sample)));
            assert!((back - i32::from(sample)).abs() <= 8 + i32::from(sample).abs() / 16, "{sample} became {back}");
        }
    }
}
