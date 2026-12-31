// Pictures in the clipboard, in both directions.
export const MAX_PICTURE_LEN = 11 * 1024 * 1024;
const TYPES = ["image/png", "image/jpeg"];
const PICTURE = 1;

export async function pictureMessage(file) {
  if (!TYPES.includes(file?.type) || file.size > MAX_PICTURE_LEN) return null;
  const bytes = new Uint8Array(await file.arrayBuffer());
  let text = "";
  for (let i = 0; i < bytes.length; i += 0x8000) text += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return { type: "clipboard_sync", content_hash: `web-${Date.now()}`, clip_kind: PICTURE, text: "", mime_type: file.type, image_b64: btoa(text) };
}
export const isPicture = (event) => event.clip_kind === PICTURE && TYPES.includes(event.mime_type) && Boolean(event.image_b64);

/** Browsers only take PNG, so other pictures are drawn once. */
async function asPng(blob) {
  if (blob.type === "image/png") return blob;
  const bitmap = await createImageBitmap(blob);
  const canvas = new OffscreenCanvas(bitmap.width, bitmap.height);
  canvas.getContext("2d").drawImage(bitmap, 0, 0);
  bitmap.close();
  return canvas.convertToBlob({ type: "image/png" });
}
export async function takePicture({ mime_type: type, image_b64: data }) {
  const blob = new Blob([Uint8Array.from(atob(data), (c) => c.charCodeAt(0))], { type });
  await navigator.clipboard.write([new ClipboardItem({ "image/png": asPng(blob) })]);
}
