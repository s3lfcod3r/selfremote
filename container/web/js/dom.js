// Elements that carry text from the other side. Text goes in as text and never as markup.
/** `doc` is the document of the window the element will be in. */
export function el(doc, tag, name = "", ...children) {
  const element = doc.createElement(tag);
  if (name) element.className = name;
  element.append(...children);
  return element;
}

export function saveFile(blob, name) {
  const link = document.createElement("a");
  link.href = URL.createObjectURL(blob);
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 10_000);
}
