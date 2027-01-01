//! Decodes the pictures in a thread of its own and hands over the newest one in the size the window needs.
use std::ffi::c_int;
use std::ptr::NonNull;
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::logic::picture::fit;

/// More waiting than this means that the computer is too slow; then it goes on with a fresh picture.
const MOST_WAITING: usize = 12;
/// A broken line must not ask for a whole picture all the time.
const KEY_PAUSE: Duration = Duration::from_millis(350);
const LARGEST_WINDOW: f32 = 8192.0;

#[repr(C)]
struct Raw { _private: [u8; 0] }

extern "C" {
    fn sr_decoder_open() -> *mut Raw;
    fn sr_decoder_feed(d: *mut Raw, data: *const u8, size: c_int) -> c_int;
    fn sr_decoder_size(d: *const Raw, width: *mut c_int, height: *mut c_int);
    fn sr_decoder_draw(d: *mut Raw, out: *mut u8, width: c_int, height: c_int) -> c_int;
    fn sr_decoder_reset(d: *mut Raw);
    fn sr_decoder_close(d: *mut Raw);
}

pub struct Decoder(NonNull<Raw>);

// SAFETY: one thread at a time uses it, which `&mut` guarantees.
unsafe impl Send for Decoder {}

impl Decoder {
    pub fn open() -> Option<Self> { NonNull::new(unsafe { sr_decoder_open() }).map(Self) }

    /// True when a new picture is there. An error when the packet was broken.
    pub fn feed(&mut self, packet: &[u8]) -> Result<bool, ()> {
        let size = c_int::try_from(packet.len()).map_err(|_| ())?;
        // SAFETY: the decoder is open, the data is valid during the call. The same is true below.
        match unsafe { sr_decoder_feed(self.0.as_ptr(), packet.as_ptr(), size) } { 1 => Ok(true), 0 => Ok(false), _ => Err(()) }
    }

    pub fn size(&self) -> Option<(u32, u32)> {
        let (mut width, mut height) = (0, 0);
        unsafe { sr_decoder_size(self.0.as_ptr(), &mut width, &mut height) };
        (width > 0 && height > 0).then_some((width as u32, height as u32))
    }

    pub fn draw(&mut self, (width, height): (u32, u32)) -> Option<Vec<u8>> {
        let mut out = vec![0; width as usize * height as usize * 4];
        (unsafe { sr_decoder_draw(self.0.as_ptr(), out.as_mut_ptr(), width as c_int, height as c_int) } == 0).then_some(out)
    }

    pub fn reset(&mut self) { unsafe { sr_decoder_reset(self.0.as_ptr()) } }
}

impl Drop for Decoder {
    fn drop(&mut self) { unsafe { sr_decoder_close(self.0.as_ptr()) } }
}

/// `size`: what is in `pixels`. `picture`: how large it was sent.
pub struct Picture { pub pixels: Vec<u8>, pub size: (u32, u32), pub picture: (u32, u32) }

enum Work { Packet { data: Vec<u8>, is_key: bool }, StartOver, Redraw }

#[derive(Default)]
struct Shared { newest: Option<Picture>, view: (f32, f32), is_overrun: bool, wants_photo: bool, photo: Option<Picture> }

pub struct Player { work: SyncSender<Work>, shared: Arc<Mutex<Shared>> }

fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> { shared.lock().unwrap_or_else(PoisonError::into_inner) }

impl Player {
    /// `on_picture`: a new one can be taken. `on_key_needed`: the other side has to send a whole picture. Both come on the thread of the player.
    pub fn start(on_picture: impl Fn() + Send + 'static, on_key_needed: impl Fn() + Send + 'static) -> Option<Self> {
        let decoder = Decoder::open()?;
        let (work, receiver) = sync_channel(MOST_WAITING);
        let shared = Arc::<Mutex<Shared>>::default();
        let other = shared.clone();
        std::thread::Builder::new().name("picture".into()).spawn(move || run(decoder, receiver, &other, on_picture, on_key_needed)).ok()?;
        Some(Self { work, shared })
    }

    /// Any thread, never waits.
    pub fn play(&self, data: &[u8], is_key: bool) {
        if let Err(TrySendError::Full(_)) = self.work.try_send(Work::Packet { data: data.to_vec(), is_key }) {
            lock(&self.shared).is_overrun = true;
        }
    }

    /// Before the first picture of a new line. The last picture stays until then.
    pub fn start_over(&self) { let _ = self.work.send(Work::StartOver); }

    /// The room in the window, in real pixels.
    pub fn set_view(&self, view: (f32, f32)) {
        let mut shared = lock(&self.shared);
        if shared.view != view {
            shared.view = view;
            drop(shared);
            let _ = self.work.try_send(Work::Redraw);
        }
    }

    pub fn take(&self) -> Option<Picture> { lock(&self.shared).newest.take() }

    /// The current picture as large as it was sent. `on_picture` tells when it is there.
    pub fn ask_photo(&self) {
        lock(&self.shared).wants_photo = true;
        let _ = self.work.try_send(Work::Redraw);
    }

    pub fn photo(&self) -> Option<Picture> { lock(&self.shared).photo.take() }
}

fn run(mut decoder: Decoder, work: Receiver<Work>, shared: &Mutex<Shared>, on_picture: impl Fn(), on_key_needed: impl Fn()) {
    let (mut needs_key, mut asked) = (true, None::<Instant>);
    let mut next = work.recv().ok();
    while let Some(now) = next.take() {
        let is_new = match now {
            Work::StartOver => {
                decoder.reset();
                needs_key = true;
                false
            }
            Work::Redraw => decoder.size().is_some(),
            Work::Packet { data, is_key } => {
                if std::mem::take(&mut lock(shared).is_overrun) { needs_key = true; }
                if needs_key && is_key {
                    decoder.reset();
                    needs_key = false;
                }
                let result = if needs_key { Ok(false) } else { decoder.feed(&data) };
                needs_key |= result.is_err();
                if needs_key && asked.is_none_or(|at| at.elapsed() >= KEY_PAUSE) {
                    asked = Some(Instant::now());
                    on_key_needed();
                }
                result.unwrap_or(false)
            }
        };
        if std::mem::take(&mut lock(shared).wants_photo) && take_photo(&mut decoder, shared) { on_picture(); }
        // What waits already is newer. Only the last one is worth the effort of drawing.
        next = work.try_recv().ok();
        if is_new && next.is_none() && show(&mut decoder, shared) {
            on_picture();
        }
        if next.is_none() {
            next = work.recv().ok();
        }
    }
}

fn take_photo(decoder: &mut Decoder, shared: &Mutex<Shared>) -> bool {
    let Some(size) = decoder.size() else { return false };
    let Some(pixels) = decoder.draw(size) else { return false };
    lock(shared).photo = Some(Picture { pixels, size, picture: size });
    true
}

fn show(decoder: &mut Decoder, shared: &Mutex<Shared>) -> bool {
    let Some(picture) = decoder.size() else { return false };
    let view = lock(shared).view;
    let frame = fit((view.0.min(LARGEST_WINDOW), view.1.min(LARGEST_WINDOW)), (picture.0 as f32, picture.1 as f32));
    let size = frame.map_or(picture, |f| ((f.width.round() as u32).max(1), (f.height.round() as u32).max(1)));
    let Some(pixels) = decoder.draw(size) else { return false };
    lock(shared).newest = Some(Picture { pixels, size, picture });
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nonsense_is_an_error_and_no_crash() {
        let mut decoder = Decoder::open().unwrap();
        assert_eq!((decoder.size(), decoder.draw((10, 10))), (None, None));
        for packet in [&[][..], &[0, 0, 1], &[1; 300], &[0, 0, 0, 1, 0x65, 9, 9, 9], &[0, 0, 0, 1, 0x67, 0xFF, 0xFF, 0xFF, 0xFF]] {
            assert!(!decoder.feed(packet).unwrap_or(false));
        }
        decoder.reset();
        assert_eq!(decoder.size(), None);
    }
}
