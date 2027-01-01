# AGENTS.md — selfremote

Kurze Orientierung für KI-Assistenten. **Diese Datei zuerst lesen, nicht die große README.**
Zum Finden: `rg -n "BEGRIFF"`. Große Dateien nur zeilenweise lesen.

## Was es ist

Fernhilfe für einen einzigen Besitzer. Wer Hilfe braucht, öffnet `SelfRemote-Hilfe.exe` und liest eine
Nummer vor. Verbinden können sich nur Geräte mit einem Zertifikat vom Hauptschlüssel des Besitzers.

## Typ & Stack

- Kern: Rust (`crates/selfremote-core`), als Bibliothek in allen Programmen
- Windows: C# / WPF, .NET 10 (`apps/windows/Hilfe`, `apps/windows/Admin`), C++ (`apps/windows/native`)
- Mac: Swift (`apps/macos`), Hilfe-Programm (`Sources/Hilfe`) und portables Admin-Programm (`Sources/Admin`), wird auf GitHub gebaut
- Linux: Rust, Hilfe-Programm (`crates/selfremote-linux`) und Admin-Programm (`crates/selfremote-linux-admin`, nutzt Bausteine der Hilfe per `#[path]`), `scripts/build-linux.sh` (`PROGRAM=admin`)
- Android: Kotlin / Compose, JNI (`apps/android`, **nur lokal**, nie auf GitHub, wird lokal gebaut)
- Dienst: Cloudflare Worker (`worker`) oder Container (`container`, Image `ghcr.io/s3lfcod3r/selfremote`)

## Bauen / Testen / Starten

```bash
cargo test -p selfremote-core                 # Kern
cd worker && node --test                      # Dienst
node scripts/check-foreign-servers.mjs        # keine fremden Server
python -X utf8 scripts/check-windows-ui.py    # Texte und Farben
node scripts/set-version.mjs 1.2.3            # Version überall setzen
cd container && npm ci && npm test            # Server
docker build -f container/Dockerfile -t selfremote-server .   # Image, danach container/test/image.sh
cd worker && npx wrangler deploy              # Dienst veröffentlichen
```

Zwei Tests des Kerns hängen vom Netz des Rechners ab und schlagen unter Windows fehl:
`ffi_same_subnet_lan_fast_path_without_mdns` und `peer_session_transparent_webrtc_upgrade_and_fallback`.

## Einstiegspunkte

- `crates/selfremote-core/src/admin.rs` — Zertifikate, wer sich verbinden darf
- `crates/selfremote-core/src/consent.rs` — Erlauben, Nur zusehen, eine Sitzung je Nummer
- `crates/selfremote-core/src/wan.rs` — Nummern, direkter Weg, Umweg
- `crates/selfremote-core/src/ffi.rs` — Schnittstelle zu C# und Kotlin
- `worker/src/index.js` — alle Adressen des Dienstes

## Regeln

- **Kennungen im Datenverkehr nicht umbenennen.** Einige heißen noch `openuu…` (`openuu/1`, `openuu://`,
  `openuu-auth-v1`, `openuu-bind:`, `openuu-coord-v1:`, `openuu-device-code-v1:`, `_openuu._udp`,
  `openuu-ctrl`, `openuu-media`, `openuu.local`, `__openuu_full_desktop__`) und die Android-Einstellungen
  `openuu_*_prefs`. Eine Änderung trennt alte von neuen Programmen, vergibt neue Nummern oder löscht
  gespeicherte Einstellungen.
- Der Kern meldet Zustände auf Chinesisch. Diese Texte sind Schlüssel: Übersetzt wird in
  `Localization.cs` und `Localization.kt`. Neue Texte immer auf Deutsch **und** Englisch.
- Das Hilfe-Programm wird mit dem Cargo-Feature `help` gebaut: Es kann niemanden steuern.
- Android hat zwei Apps in einem Projekt: `src/admin` (Cargo-Feature `admin-app`) und `src/help`
  (Cargo-Feature `help`), Gemeinsames liegt in `src/main`. Keine der beiden enthält den Teil der anderen.
- Das portable Admin-Programm (`PORTABLE`) richtet keinen Windows-Dienst ein: Es entpackt seine
  Bibliotheken in einen temporären Ordner, dem ein Dienst mit Systemrechten nicht trauen darf.
- Gebaut wird lokal. Einzige Ausnahme: `build-macos.yml` baut und testet beide Programme für den Mac.
  Das Admin-Programm bekommt einen eigenen Kern ohne das Feature `help` und bietet nie eine Verbindung an.
  Keine weiteren Workflows. Auf GitHub liegen Quellcode und fertiges Image.
- Hauptschlüssel, Zertifikate, Keystores und Passwörter gehören nie ins Repository.
- `LICENSE` nennt den Urheber von OpenUU. Diese Zeile muss bleiben.
- Jede Änderung: neue Version mit `set-version.mjs` (eine Nummer für Server und alle Programme, auch ohne Änderung) und ein Eintrag oben in `CHANGELOG.md` (🇬🇧 und 🇩🇪).
