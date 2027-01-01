//! What files and command line need from the line. The core does it, the tests put something else in its place.
use std::path::Path;

use crate::bridge::Core;

pub trait Wire: Send + Sync {
    fn ask_files(&self, question: &serde_json::Value) -> bool;
    fn upload(&self, id: &str, from: &Path, to: &str) -> bool;
    fn download(&self, id: &str, request: u64, from: &str, to: &Path) -> bool;
    fn cancel_transfer(&self, id: &str);
    fn open_terminal(&self, id: u32, size: (usize, usize)) -> bool;
    fn write_terminal(&self, id: u32, content: &str);
    fn resize_terminal(&self, id: u32, size: (usize, usize));
    fn close_terminal(&self, id: u32);
    fn credit_terminal(&self, id: u32, bytes: usize);
}

impl Wire for Core {
    fn ask_files(&self, question: &serde_json::Value) -> bool { Core::ask_files(self, question) }
    fn upload(&self, id: &str, from: &Path, to: &str) -> bool { Core::upload(self, id, from, to) }
    fn download(&self, id: &str, request: u64, from: &str, to: &Path) -> bool { Core::download(self, id, request, from, to) }
    fn cancel_transfer(&self, id: &str) { Core::cancel_transfer(self, id) }
    fn open_terminal(&self, id: u32, size: (usize, usize)) -> bool { Core::open_terminal(self, id, size) }
    fn write_terminal(&self, id: u32, content: &str) { Core::write_terminal(self, id, content) }
    fn resize_terminal(&self, id: u32, size: (usize, usize)) { Core::resize_terminal(self, id, size) }
    fn close_terminal(&self, id: u32) { Core::close_terminal(self, id) }
    fn credit_terminal(&self, id: u32, bytes: usize) { Core::credit_terminal(self, id, bytes) }
}
