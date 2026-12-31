//! H.264 and AAC, see native/encoder.c.
use std::ffi::{c_char, c_int, CStr};

use crate::quality::Picture;

#[repr(C)]
struct RawPacket { data: *const u8, size: usize, is_key: c_int }

extern "C" {
    fn sr_encoder_open(sw: c_int, sh: c_int, w: c_int, h: c_int, fps: c_int, bitrate: c_int, hardware: c_int) -> *mut u8;
    fn sr_encoder_encode(e: *mut u8, bgrx: *const u8, stride: c_int, key: c_int, out: *mut RawPacket) -> c_int;
    fn sr_encoder_set_bitrate(e: *mut u8, bitrate: c_int) -> c_int;
    fn sr_encoder_name(e: *const u8) -> *const c_char;
    fn sr_encoder_close(e: *mut u8);
    fn sr_aac_open(rate: c_int, channels: c_int, bitrate: c_int) -> *mut u8;
    fn sr_aac_encode(a: *mut u8, pcm: *const i16, out: *mut u8, capacity: c_int) -> c_int;
    fn sr_aac_close(a: *mut u8);
}

pub struct Packet<'a> { pub data: &'a [u8], pub is_key: bool }

pub struct Broken;

pub struct Encoder { raw: *mut u8, source: (u32, u32), pub picture: Picture }

impl Encoder {
    pub fn open(source: (u32, u32), picture: Picture, allow_hardware: bool) -> Option<Self> {
        // SAFETY: plain numbers; NULL is checked.
        let raw = unsafe {
            sr_encoder_open(source.0 as c_int, source.1 as c_int, picture.width as c_int, picture.height as c_int,
                picture.fps as c_int, picture.bitrate as c_int, allow_hardware.into())
        };
        (!raw.is_null()).then_some(Self { raw, source, picture })
    }

    pub fn fits(&self, source: (u32, u32), wanted: &Picture) -> bool {
        self.source == source && (self.picture.width, self.picture.height, self.picture.fps) == (wanted.width, wanted.height, wanted.fps)
    }

    /// None when this encoder has no packet yet.
    pub fn encode(&mut self, bgrx: &[u8], stride: usize, want_key: bool) -> Result<Option<Packet<'_>>, Broken> {
        assert!(stride >= self.source.0 as usize * 4 && bgrx.len() >= stride * self.source.1 as usize);
        let mut out = RawPacket { data: std::ptr::null(), size: 0, is_key: 0 };
        // SAFETY: the size of the picture was checked above, the packet stays valid until the next call.
        match unsafe { sr_encoder_encode(self.raw, bgrx.as_ptr(), stride as c_int, want_key.into(), &mut out) } {
            0 if !out.data.is_null() && out.size > 0 =>
                Ok(Some(Packet { data: unsafe { std::slice::from_raw_parts(out.data, out.size) }, is_key: out.is_key != 0 })),
            0 | 1 => Ok(None),
            _ => Err(Broken),
        }
    }

    /// False when the encoder has to be opened again for it.
    pub fn set_bitrate(&mut self, bitrate: u32) -> bool {
        // SAFETY: raw is valid until Drop.
        let is_taken = unsafe { sr_encoder_set_bitrate(self.raw, bitrate as c_int) } == 0;
        if is_taken {
            self.picture.bitrate = bitrate;
        }
        is_taken
    }

    pub fn name(&self) -> &str {
        // SAFETY: a constant text.
        unsafe { CStr::from_ptr(sr_encoder_name(self.raw)) }.to_str().unwrap_or("")
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        // SAFETY: the only owner.
        unsafe { sr_encoder_close(self.raw) };
    }
}

pub struct Aac { raw: *mut u8, channels: usize, out: Vec<u8> }

impl Aac {
    pub const FRAMES: usize = 1024;

    pub fn open(rate: u32, channels: u8, bitrate: u32) -> Option<Self> {
        // SAFETY: plain numbers; NULL is checked.
        let raw = unsafe { sr_aac_open(rate as c_int, channels.into(), bitrate as c_int) };
        (!raw.is_null()).then(|| Self { raw, channels: channels.into(), out: vec![0; 16 * 1024] })
    }

    /// `pcm`: FRAMES times all channels.
    pub fn encode(&mut self, pcm: &[i16]) -> Option<&[u8]> {
        assert_eq!(pcm.len(), Self::FRAMES * self.channels);
        // SAFETY: the length was checked above.
        let size = unsafe { sr_aac_encode(self.raw, pcm.as_ptr(), self.out.as_mut_ptr(), self.out.len() as c_int) };
        (size > 0).then(|| &self.out[..size as usize])
    }
}

impl Drop for Aac {
    fn drop(&mut self) {
        // SAFETY: the only owner.
        unsafe { sr_aac_close(self.raw) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn software_encodes_scales_and_changes_its_bitrate() {
        let picture = Picture { width: 640, height: 360, fps: 30, bitrate: 2_000_000 };
        let mut encoder = Encoder::open((1280, 720), picture, false).unwrap();
        assert_eq!(encoder.name(), "openh264");
        let mut screen = vec![0x40u8; 1280 * 720 * 4];
        let first = encoder.encode(&screen, 1280 * 4, false).ok().flatten().unwrap();
        assert!(first.is_key && first.data.starts_with(&[0, 0, 0, 1]));
        screen[..400_000].fill(0xC0);
        assert!(!encoder.encode(&screen, 1280 * 4, false).ok().flatten().unwrap().is_key);
        assert!(encoder.set_bitrate(500_000));
        assert!(encoder.encode(&screen, 1280 * 4, true).ok().flatten().unwrap().is_key);
    }

    #[test]
    fn aac_packets_have_a_header_with_their_size() {
        let mut aac = Aac::open(48_000, 2, 128_000).unwrap();
        let pcm: Vec<i16> = (0..2048).map(|i| ((i as f32 * 0.05).sin() * 9000.0) as i16).collect();
        let packets: Vec<Vec<u8>> = (0..6).filter_map(|_| aac.encode(&pcm).map(<[u8]>::to_vec)).collect();
        assert!(packets.len() >= 4);
        for p in packets {
            assert_eq!((p[0], p[1]), (0xFF, 0xF1));
            assert_eq!(usize::from(p[3] & 3) << 11 | usize::from(p[4]) << 3 | usize::from(p[5] >> 5), p.len());
        }
    }
}
