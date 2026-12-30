# Browser probe

Tries the browser client (`crates/selfremote-web`) against a generated test picture. Local only, with a throwaway root key.

1. Build the client: `RUSTFLAGS='--cfg getrandom_backend="wasm_js"' cargo build --manifest-path crates/selfremote-web/Cargo.toml --target wasm32-unknown-unknown --release`
2. `wasm-bindgen --target web --no-typescript --out-dir container/web/pkg <…>/selfremote_web.wasm` (version 0.2.130)
3. Server: start `container/src/main.js` with the public half of the throwaway key from `container/test/keys.mjs` as `SELFREMOTE_KEY`.
4. Host: `cargo run --release --manifest-path tools/browser-probe/Cargo.toml -- http://127.0.0.1:8080/ <folder> 1920x1080 30 6000` (needs ffmpeg). `<folder>/probe.json` holds its throwaway keys. With `PROBE_FILES=<folder>` it also offers the files of that folder and a terminal of this computer.
5. Register the host at the server under its number, open the web interface and connect.

The host ignores the relay budget of the real programs, so high bit rates over the relay queue up here.
