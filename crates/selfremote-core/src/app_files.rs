//! Answers of an app that shows the files itself. On Android the person picks a
//! folder and only the app can read it, so the core just carries what it says.

use serde::Deserialize;

use crate::protocol::pb::{self, control_envelope::Payload};

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Answer {
    Refused { req_id: u64 },
    Done { req_id: u64 },
    Roots { req_id: u64, roots: Vec<Root> },
    List { req_id: u64, path: String, parent: String, entries: Vec<Entry> },
    /// A received file is in its place, or could not be put there.
    Stored { transfer_id: String, path: String, size: u64, ok: bool },
}

#[derive(Deserialize)]
struct Root {
    label: String,
    path: String,
}

#[derive(Deserialize)]
struct Entry {
    name: String,
    path: String,
    is_dir: bool,
    size: u64,
}

const DONE: u32 = 0;
const FAILED: u32 = 3;

fn response(req_id: u64, ok: bool, result: Option<pb::fs_response::Result>) -> Payload {
    let error = if ok { String::new() } else { "not possible".into() };
    Payload::FsResp(pb::FsResponse { req_id, ok, error, result })
}

/// None when the text is not an answer.
pub(crate) fn answer(json: &str) -> Option<Payload> {
    use pb::fs_response::Result;
    Some(match serde_json::from_str(json).ok()? {
        Answer::Refused { req_id } => response(req_id, false, None),
        Answer::Done { req_id } => response(req_id, true, None),
        Answer::Roots { req_id, roots } => {
            let home_path = roots.first().map(|r| r.path.clone()).unwrap_or_default();
            let roots = roots
                .into_iter()
                .map(|r| pb::FsRootEntry { label: r.label, path: r.path, kind: "custom".into() })
                .collect();
            response(req_id, true, Some(Result::Roots(pb::FsRootsResp {
                home_path,
                path_separator: "/".into(),
                host_os: std::env::consts::OS.into(),
                restricted_root: true,
                roots,
            })))
        }
        Answer::List { req_id, path, parent, entries } => {
            let entries = entries
                .into_iter()
                .map(|e| pb::FsEntry { name: e.name, path: e.path, is_dir: e.is_dir, size: e.size, ..Default::default() })
                .collect();
            response(req_id, true, Some(Result::ListDir(pb::FsListDirResp { path, parent_path: parent, entries })))
        }
        Answer::Stored { transfer_id, path, size, ok } => Payload::FileTransferProgress(pb::FileTransferProgress {
            transfer_id,
            remote_path: path,
            total_bytes: size,
            transferred_bytes: if ok { size } else { 0 },
            state: if ok { DONE } else { FAILED },
            ..Default::default()
        }),
    })
}
