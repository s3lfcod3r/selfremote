// Reads the body of a request up to a limit.
const MAX_IGNORED_LEN = 1024 * 1024;

/** The body, or null when it is longer than `max`. */
export async function readBody(message, max) {
  const chunks = [];
  let length = 0;
  for await (const chunk of message) {
    length += chunk.length;
    if (length <= max) chunks.push(chunk);
    // A little more is read and dropped, so that the caller gets the answer.
    else if (length > MAX_IGNORED_LEN) return null;
  }
  return length > max ? null : Buffer.concat(chunks);
}

/** A connection with an unread rest cannot carry another request, it would hang. */
export const closeUnread = (message) => (message.complete ? {} : { connection: "close" });
