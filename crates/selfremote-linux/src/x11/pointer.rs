//! Tells the other side which shape the pointer has.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use x11rb::connection::Connection;
use x11rb::protocol::xfixes::{ConnectionExt as _, CursorNotifyMask};
use x11rb::rust_connection::RustConnection;

use crate::bridge::Bridge;
use crate::pointer::{straight, PointerSender, Shape};

const PAUSE: Duration = Duration::from_millis(30);

pub struct PointerWatch { is_over: Arc<AtomicBool>, thread: Option<JoinHandle<()>> }

impl PointerWatch {
    pub fn start(bridge: Arc<Bridge>) -> Self {
        let is_over = Arc::new(AtomicBool::new(false));
        let inner = is_over.clone();
        let thread = std::thread::Builder::new().name("pointer".into()).spawn(move || {
            if watch(bridge, &inner).is_none() {
                eprintln!("pointer: its shape is not available");
            }
        });
        Self { is_over, thread: thread.ok() }
    }
}

impl Drop for PointerWatch {
    fn drop(&mut self) {
        self.is_over.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn watch(bridge: Arc<Bridge>, is_over: &AtomicBool) -> Option<()> {
    let (c, number) = RustConnection::connect(None).ok()?;
    let root = c.setup().roots[number].root;
    c.xfixes_query_version(5, 0).ok()?.reply().ok()?;
    c.xfixes_select_cursor_input(root, CursorNotifyMask::DISPLAY_CURSOR).ok()?.check().ok()?;
    let mut sender = PointerSender::new(bridge);
    let mut is_changed = true;
    while !is_over.load(Ordering::Acquire) {
        while c.poll_for_event().ok()?.is_some() {
            is_changed = true;
        }
        if std::mem::take(&mut is_changed) {
            let image = c.xfixes_get_cursor_image_and_name().ok()?.reply().ok()?;
            let rgba = image.cursor_image.iter().flat_map(|p| {
                let [b, g, r, a] = p.to_le_bytes();
                straight(r, g, b, a)
            }).collect();
            let shape = Shape { width: image.width.into(), height: image.height.into(), hot: (image.xhot.into(), image.yhot.into()), rgba };
            sender.send(&String::from_utf8_lossy(&image.name), &shape);
        }
        std::thread::sleep(PAUSE);
    }
    Some(())
}
