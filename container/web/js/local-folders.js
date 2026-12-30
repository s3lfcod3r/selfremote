// Folders of this computer. A browser never sees the drives by itself: the
// person picks a folder once, and the browser remembers it together with the
// permission. Without that ability (phones, Firefox) only single files work.
const DB = "selfremote-folders";
const STORE = "folders";
const WRITE = { mode: "readwrite" };

export const canPickFolders = () => typeof window.showDirectoryPicker === "function";

function openDb() {
  return new Promise((done, fail) => {
    const request = indexedDB.open(DB, 1);
    request.onupgradeneeded = () => request.result.createObjectStore(STORE, { autoIncrement: true });
    request.onsuccess = () => done(request.result);
    request.onerror = () => fail(request.error);
  });
}
async function inStore(mode, work) {
  const db = await openDb();
  try {
    return await new Promise((done, fail) => {
      const request = work(db.transaction(STORE, mode).objectStore(STORE));
      request.onsuccess = () => done(request.result);
      request.onerror = () => fail(request.error);
    });
  } finally {
    db.close();
  }
}

/** The folders picked earlier. Private windows may refuse to store any. */
export const pickedFolders = () => inStore("readonly", (store) => store.getAll()).catch(() => []);

/** Asks for a folder, null when the person cancels. */
export async function pickFolder() {
  let folder;
  try {
    folder = await window.showDirectoryPicker({ id: "selfremote", ...WRITE });
  } catch (error) {
    if (error.name === "AbortError") return null;
    throw error;
  }
  const known = await Promise.all((await pickedFolders()).map((other) => other.isSameEntry(folder)));
  if (!known.includes(true)) await inStore("readwrite", (store) => store.add(folder)).catch(() => {});
  return folder;
}

export async function mayUse(folder) {
  if ((await folder.queryPermission(WRITE)) === "granted") return true;
  return (await folder.requestPermission(WRITE)) === "granted";
}

export async function listFolder(folder) {
  const handles = [];
  for await (const handle of folder.values()) handles.push(handle);
  return Promise.all(handles.map(async (handle) => {
    const isDir = handle.kind === "directory";
    // A file that is locked or gone still belongs into the list.
    const size = isDir ? 0 : await handle.getFile().then((file) => file.size, () => 0);
    return { name: handle.name, isDir, size, handle };
  }));
}
