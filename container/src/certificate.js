// Certificate of the web interface. Browsers only show the picture over https.
// Without own files (web.crt and web.key) one is made at the first start.
import { execFile } from "node:child_process";
import { X509Certificate } from "node:crypto";
import { chmodSync, existsSync, readFileSync, renameSync } from "node:fs";
import { join } from "node:path";
import { promisify } from "node:util";

const run = promisify(execFile);
const VALID_DAYS = 3650;

export async function webCertificate(folder) {
  const [cert, key] = [join(folder, "web.crt"), join(folder, "web.key")];
  if (!existsSync(cert) || !existsSync(key)) {
    await run("openssl", [
      "req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1", "-nodes",
      "-days", String(VALID_DAYS), "-subj", "/CN=SelfRemote", "-addext", "subjectAltName=DNS:selfremote",
      "-keyout", `${key}.new`, "-out", `${cert}.new`,
    ]);
    chmodSync(`${key}.new`, 0o600);
    renameSync(`${key}.new`, key);
    renameSync(`${cert}.new`, cert);
  }
  const pair = { cert: readFileSync(cert), key: readFileSync(key) };
  return { ...pair, fingerprint: new X509Certificate(pair.cert).fingerprint256 };
}
