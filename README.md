<div align="center">

<img src="assets/logo.png" width="240" alt="SelfRemote logo" />

**Remote help for people you know — they open one file and read out a number, and only your own devices can connect.**<br>
*Fernhilfe für Leute, die du kennst — sie öffnen eine Datei und lesen eine Nummer vor, und nur deine eigenen Geräte kommen drauf.*

![Version](https://img.shields.io/badge/version-1.7.0-33A78C)
![License](https://img.shields.io/badge/license-MIT-8A9CAA)
![Core](https://img.shields.io/badge/core-Rust-1F7763)
![Windows](https://img.shields.io/badge/windows-.NET%2010%20%2B%20WPF-43D3AD)
![App](https://img.shields.io/badge/android-Kotlin%20%2B%20Compose-9DBDD0)
![Deploy](https://img.shields.io/badge/deploy-GHCR%20%2B%20Unraid%20%C2%B7%20Cloudflare-6F95AD)
[![Ko-fi](https://img.shields.io/badge/Ko--fi-support%20me-FF5E5B?logo=ko-fi&logoColor=white)](https://ko-fi.com/s3lfcod3r)

**[🇬🇧 English](#-english) · [🇩🇪 Deutsch](#-deutsch)**

📰 **What's new / Neuigkeiten** → [CHANGELOG.md](CHANGELOG.md)

</div>

---

<a id="-english"></a>

## 🇬🇧 English

The person who needs help opens the help program for Windows, Mac, Linux or Android and reads out a **nine-digit number**. You type it into the admin program on your computer or phone, they click **Allow**, and you see their screen. It is **not** a service for everybody: the help program accepts only devices that hold a certificate from the owner's key, so strangers cannot use it for their own remote access.

Part of the **Self** family (SelfMailer, SelfDashboard, SelfAuthenticator …) — same design system. The service behind it runs **as a container on your own server** (GHCR → Unraid) or as a small Cloudflare Worker.

> **TL;DR** — one file, no installation · nine-digit number · only certified admin devices · direct and encrypted, a server as a detour · help for Windows, Mac, Linux and Android · light/dark · 12 languages.

### 📑 Table of contents

[Features](#en-features) · [Architecture](#en-architecture) · [Quick start](#en-quick-start) · [Configuration](#en-configuration) · [Android app](#en-android) · [API overview](#en-api) · [Security](#en-security) · [Tech stack](#en-tech-stack) · [Development](#en-development) · [Roadmap](#en-roadmap)

<a id="en-features"></a>

### ✨ Features

**🙋 Help program** (`SelfRemote-Hilfe.exe`)
- **One file**, no installation, no account
- Shows a **number for exactly one session** — afterwards it is worthless
- The person chooses **View and control** or **View only**, can take control back and can **end** the session at any time
- **Messages** to each other, and the person who helps can **draw** on the screen to point something out
- Facts about the computer, a **restart** that comes back, and **administrator rights** only after the person allowed each of them. For the rights Windows asks once more, and they end with the session
- **Talk to each other**: everybody switches on only their own microphone, both are off at first
- Leaves **no settings** on the computer, and a **log only if you save it** yourself, without private contents
- **Cannot control anybody** — that part is not built in

**🍎 Help program for the Mac** (macOS 14 or newer) — new, tested only by machine so far
- See and control, shared clipboard for text and the sound of the Mac. Talking to each other is not built in yet
- **Files and command line are always closed**
- Messages, drawing on the screen, and facts about the computer after a question. A restart and administrator rights only exist on Windows
- macOS asks once for the right to record the screen and to control. After the first start the program has to be allowed under **System Settings → Privacy & Security**

**🍎 Admin program for the Mac** (`SelfRemote-Admin.app`, macOS 14 or newer) — new, tested only by machine so far
- Unzip and open, **nothing is installed**. Unlocked once with a file from the web interface, like the portable one for Windows
- The whole screen with sound, mouse, keyboard with accents and shared clipboard for text; **Command** acts as **Ctrl** on Windows and Linux
- Files and command line only after the other person has allowed each of them. No microphone and no single windows yet
- Switch screens, draw, write messages, save the picture, ask for facts, a restart or administrator rights, and wake up your own computers
- **Nobody can control this Mac through it** — it never offers a connection. Its key lies in `~/Library/Application Support/SelfRemote-Admin`, readable only for you

**🐧 Help program for Linux** (AppImage, 64 bit) — new, tested only by machine so far
- Same number and same questions as under Windows, with files, command line, sound and talking to each other
- Messages, drawing on the screen, and facts about the computer after a question. A restart and administrator rights only exist on Windows
- X11 and Wayland (tested with GNOME). Drawing and switching screens need X11. After the download the file has to be marked as executable

**🐧 Admin program for Linux** (`SelfRemote-Admin-Linux.AppImage`, 64 bit) — new, tested only by machine so far
- One file, **nothing is installed**. Unlocked once with a file from the web interface, like the portable one for Windows
- The whole screen with sound, mouse, keyboard and shared clipboard for text, a full screen mode and **my computers** with online status
- Files and command line only after the other person has allowed each of them. No microphone and no single windows yet
- Switch screens, draw, write messages, save the picture, ask for facts, a restart or administrator rights, and wake up your own computers
- **Nobody can control this computer through it** — it never offers a connection

**📺 Help app for Android** (phone, tablet, TV box)
- Same number, same **Allow** — works with fingers and with a remote control
- **Viewing** works at once; for **controlling**, the app leads through the one switch Android asks for and turns it off again after the session
- Receives text and files, lets you **talk to each other**, and shows **one folder that the person picks**, but gives no access to other files, sound or a command line
- Messages in both directions, facts about the device after a question, and drawing on the screen while the switch for controlling is on
- Protected content (banking apps, films) stays black — Android decides that

**🖥️ Admin program for Windows**
- **One portable file**, or a setup with start menu entry
- **Whole screen** or **single windows**, with sound
- **Files**, **command line** and **clipboard** of the other computer. The person there has to allow files and the command line one by one
- **My computers**: address book with online status and a history of past sessions
- **Permanent access** for your own computers as a Windows service, also on the lock screen (needs the setup)
- **Switch screens**, draw, write messages, save the picture, ask for facts, a restart or administrator rights
- **Wake up** your own computers in the same network

**📱 Admin app for Android**
- Connect by number, touch control, on-screen keyboard with special keys
- Switch screens, draw, write messages, save the picture, ask for facts, a restart or administrator rights, and wake up your own computers
- Address book and history

**🎨 Design**
- **Light and dark**, following the system or chosen by hand
- **12 languages**, chosen by the language of the system or browser: German, English, French, Italian, Spanish, Portuguese, Dutch, Polish, Czech, Danish, Swedish and Finnish. English everywhere else.

<a id="en-architecture"></a>

### 🧭 Architecture

```text
  Help program                                   Admin program
  (Windows / Mac / Linux / Android)      (Windows / Mac / Linux / Android)
        │                                             │
        │   picture, sound, input, files (encrypted)  │
        ├─────────────────── direct ──────────────────┤
        │                                             │
        │            if there is no direct way        │
        └────────►  Cloudflare Worker  ◄──────────────┘
                    · numbers (D1)
                    · detour for encrypted data
                      (Durable Object)
```

Cloudflare is needed to find each other by number. The session itself goes from device to device. Only if both networks block the direct way, the still encrypted data takes the detour.

| Folder | Content |
|---|---|
| `apps/windows/Hilfe` | help program |
| `apps/windows/Admin` | admin program for Windows |
| `apps/macos` | help program and admin program for the Mac |
| `crates/selfremote-linux` | help program for Linux |
| `crates/selfremote-linux-admin` | admin program for Linux |
| `apps/windows/native` | screen capture and video in C++ |
| `crates/selfremote-core` | connection, encryption, permissions |
| `crates/selfremote-cli` | command line tool, creates keys and certificates |
| `container` | the same service as a container, with web interface and remote control in the browser |
| `unraid` | template for Unraid |
| `worker` | Cloudflare Worker: numbers and detour |
| `website` | download page |
| `tools/relay-bench` | measures the detour |

<a id="en-quick-start"></a>

### 🚀 Quick start

SelfRemote belongs to **one owner**. There are two ways to run your own copy.

**🐳 Your own server** — image `ghcr.io/s3lfcod3r/selfremote:latest`, no building needed. The key is made in the browser when you choose your password:

```bash
mkdir data && sudo chown 1000:1000 data
docker run -d --name selfremote --restart unless-stopped \
  --read-only --cap-drop ALL --security-opt no-new-privileges --memory 256m \
  -p 8097:8080 -p 8098:8081 -v "$PWD/data:/data" ghcr.io/s3lfcod3r/selfremote:latest
```

Open `https://<server>:8098` right away and choose your password. **Unraid:** use the template [`unraid/selfremote.xml`](unraid/selfremote.xml); the data folder has to belong to `99:100`. Everything else, from the reverse proxy to phone control → [container/README.md](container/README.md). Ready-made programs are under [Releases](https://github.com/s3lfcod3r/selfremote/releases/latest): put them into `/data/programs`, your server enters its address when they are downloaded there. Opened directly from GitHub they have no server and only say so.

**☁️ Cloudflare** — with your own key and your own account:

```bash
# 1. Create your key. Keep the file secret and make a backup.
cargo run -p selfremote-cli -- admin-key init root.key

# 2. Enter the printed public half in
#    crates/selfremote-core/src/admin.rs and worker/src/admin-root.js

# 3. Publish the worker (enter your database id in wrangler.toml first)
cd worker
npm install
npx wrangler d1 create selfremote-coord-db
npx wrangler deploy
```

Enter the address of your worker in `crates/selfremote-core/src/identity.rs`, `apps/windows/Admin/Shared/SelfRemoteModels.cs` and `apps/windows/Admin/App/AppState.cs`, then build the programs (see [Development](#en-development)). To approve a device:

```bash
cargo run -p selfremote-cli -- admin-key issue root.key <device key> <days> admin.cert
```

<a id="en-configuration"></a>

### ⚙️ Configuration

The programs need no configuration. The worker reads these settings from `worker/wrangler.toml`:

| Setting | Required | Default | Purpose |
|---|---|---|---|
| `DB` | yes | – | D1 database for the numbers |
| `RELAY` | yes | – | Durable Object for the detour |
| `REGISTER_LIMIT` | no | 20 per minute | registrations per internet address |
| `RELAY_LIMIT` | no | 60 per minute | new detour connections per internet address |
| `REVOKED` | no | – | signed list of revoked devices, from `admin-key revoke` |

<a id="en-android"></a>

### 📱 Android apps

Admin app `com.selfremote.admin` (arm64) and help app `com.selfremote.help` (arm64 and 32 bit, also for TV boxes), Android 8 or newer. Their source code is not in this repository; they are built and signed on the owner's computer, the key never leaves it. After installing, the admin app shows its device key. Issue a certificate for it and import that in the app.

<a id="en-api"></a>

### 🔌 API overview

| Group | Endpoints |
|---|---|
| Registration (signed by the device) | `POST /v1/register` |
| Lookup (admin certificate required) | `GET /v1/resolve/:number` · `GET /v1/resolve-endpoint/:key` · `POST /v1/resolve-batch` |
| Detour | `GET /relay` (WebSocket) · `GET /ping` |
| Status | `GET /health` |

<a id="en-security"></a>

### 🛡️ Security

- **Only approved devices**: the help program checks the certificate itself, and the worker answers lookups only for certified devices
- The **root key** is neither in this repository nor at Cloudflare
- **End-to-end encrypted**; the detour carries only encrypted data
- A device can register **only itself**: its address is its public key, and every registration is signed
- Entries are **deleted after three days** at the latest, there is no log of individual requests
- **Administrator rights** on Windows: a second part of the program runs as a service for the session only, from a folder that only administrators can change. It delivers the picture and takes mouse and keyboard. Connection, permissions and files stay in the normal part. During that time it trusts the programs of the same Windows user as much as the help program itself
- The help program loads **no foreign libraries** lying next to it
- `scripts/check-foreign-servers.mjs` stops a build that would contact a server of somebody else
- **Deliberate trade-off:** the programs are not signed, so Windows shows a warning when they are opened for the first time
- What is transmitted: [PRIVACY.md](PRIVACY.md)

Found a vulnerability? Please write to info@selfcoder.de instead of opening a public issue. Security update history → [CHANGELOG.md](CHANGELOG.md) (entries marked 🔒).

<a id="en-tech-stack"></a>

### 🧱 Tech stack

| Part | Tech |
|---|---|
| Core | Rust · iroh · quinn · rustls · str0m |
| Windows | .NET 10 · WPF · Media Foundation · Direct3D 11 |
| Mac | Swift · SwiftUI · ScreenCaptureKit · VideoToolbox |
| Linux | Rust · iced · PipeWire · X11 |
| Android | Kotlin · Jetpack Compose · JNI |
| Service | Node.js 24 · SQLite in a container, or Cloudflare Workers · D1 · Durable Objects |
| Builds | Docker · MinGW · Inno Setup on our own machine, only the Mac programs on GitHub |

<a id="en-development"></a>

### 🛠️ Development

Everything is built locally except the programs for the Mac, which need a Mac and are built on GitHub (`.github/workflows/build-macos.yml`). The server:

```bash
docker build -f container/Dockerfile -t selfremote-server .
sudo container/test/image.sh selfremote-server
```

On Windows with Rust, the .NET 10 SDK and the Visual Studio C++ tools:

```powershell
./scripts/build-help.ps1      # help program
./scripts/build-windows.ps1   # admin program
```

Tests:

```bash
cargo test -p selfremote-core
(cd worker && node --test)
(cd container && npm ci && npm test)
```

One version number for everything: `node scripts/set-version.mjs 1.2.3`

<a id="en-roadmap"></a>

### 🗺️ Roadmap

- [x] Help program and admin program for Windows
- [x] Admin app for Android
- [x] Own service at Cloudflare, no foreign servers
- [x] Own server as a container, remote control in the browser
- [x] Help app for Android phones, tablets and TV boxes
- [x] Help programs for Mac and Linux
- [x] Admin programs for Mac and Linux

<p align="right"><a href="#-english">⬆ back to top</a></p>

---

<a id="-deutsch"></a>

## 🇩🇪 Deutsch

Wer Hilfe braucht, öffnet das Hilfe-Programm für Windows, Mac, Linux oder Android und liest eine **neunstellige Nummer** vor. Du tippst sie im Admin-Programm am Computer oder Handy ein, die andere Person klickt auf **Erlauben**, und du siehst ihren Bildschirm. Es ist **kein** Dienst für jedermann: Das Hilfe-Programm nimmt nur Geräte an, die ein Zertifikat vom Schlüssel des Besitzers haben. Fremde können es also nicht für eigene Fernwartung benutzen.

Teil der **Self**-Familie (SelfMailer, SelfDashboard, SelfAuthenticator …) — gleiches Design-System. Der Dienst dahinter läuft **als Container auf deinem eigenen Server** (GHCR → Unraid) oder als kleiner Cloudflare Worker.

> **Kurz** — eine Datei, keine Installation · neunstellige Nummer · nur zertifizierte Admin-Geräte · direkt und verschlüsselt, ein Server als Umweg · Hilfe für Windows, Mac, Linux und Android · hell/dunkel · 12 Sprachen.

### 📑 Inhaltsverzeichnis

[Funktionen](#de-funktionen) · [Architektur](#de-architektur) · [Schnellstart](#de-schnellstart) · [Konfiguration](#de-konfiguration) · [Android-App](#de-android) · [API-Übersicht](#de-api) · [Sicherheit](#de-sicherheit) · [Tech-Stack](#de-tech-stack) · [Entwicklung](#de-entwicklung) · [Roadmap](#de-roadmap)

<a id="de-funktionen"></a>

### ✨ Funktionen

**🙋 Hilfe-Programm** (`SelfRemote-Hilfe.exe`)
- **Eine Datei**, keine Installation, kein Konto
- Zeigt eine **Nummer für genau eine Sitzung** — danach ist sie wertlos
- Die Person wählt **Sehen und steuern** oder **Nur zusehen**, kann die Steuerung zurücknehmen und die Sitzung jederzeit **beenden**
- **Nachrichten** in beide Richtungen, und die helfende Person kann auf dem Bildschirm etwas **einzeichnen**
- Angaben zum Computer, ein **Neustart** mit Wiederkommen und **Admin-Rechte** erst, wenn die Person jedes davon erlaubt hat. Bei den Admin-Rechten fragt Windows noch einmal, und sie enden mit der Sitzung
- **Miteinander sprechen**: Jeder schaltet nur sein eigenes Mikrofon ein, beide sind anfangs aus
- Hinterlässt **keine Einstellungen** auf dem Computer und ein **Protokoll nur, wenn du es selbst speicherst**, ohne private Inhalte
- **Kann niemanden steuern** — dieser Teil ist nicht eingebaut

**🍎 Hilfe-Programm für den Mac** (ab macOS 14) — neu, bisher nur automatisch getestet
- Sehen und steuern, gemeinsame Zwischenablage für Text und der Ton des Macs. Miteinander sprechen geht dort noch nicht
- **Dateien und Befehlszeile sind immer zu**
- Nachrichten, Einzeichnen auf dem Bildschirm und Angaben zum Computer nach einer Frage. Neustart und Admin-Rechte gibt es nur unter Windows
- macOS fragt einmal nach dem Recht, den Bildschirm aufzunehmen und zu steuern. Nach dem ersten Start muss das Programm unter **Systemeinstellungen → Datenschutz & Sicherheit** erlaubt werden

**🍎 Admin-Programm für den Mac** (`SelfRemote-Admin.app`, ab macOS 14) — neu, bisher nur automatisch getestet
- Entpacken und öffnen, **nichts wird installiert**. Einmal freischalten mit einer Datei aus der Web-Oberfläche, wie beim portablen für Windows
- Der ganze Bildschirm mit Ton, Maus, Tastatur mit Akzenten und gemeinsamer Zwischenablage für Text; **Command** wirkt unter Windows und Linux wie **Strg**
- Dateien und Befehlszeile erst, wenn die andere Person beides einzeln erlaubt hat. Mikrofon und einzelne Fenster gibt es noch nicht
- Bildschirm wechseln, einzeichnen, Nachrichten schreiben, Bild speichern, Angaben, Neustart oder Admin-Rechte anfragen und eigene Rechner aufwecken
- **Niemand kann diesen Mac darüber steuern** — es bietet nie eine Verbindung an. Sein Schlüssel liegt in `~/Library/Application Support/SelfRemote-Admin`, lesbar nur für dich

**🐧 Hilfe-Programm für Linux** (AppImage, 64 Bit) — neu, bisher nur automatisch getestet
- Gleiche Nummer und gleiche Fragen wie unter Windows, mit Dateien, Befehlszeile, Ton und Sprechen
- Nachrichten, Einzeichnen auf dem Bildschirm und Angaben zum Computer nach einer Frage. Neustart und Admin-Rechte gibt es nur unter Windows
- X11 und Wayland (getestet mit GNOME). Einzeichnen und Bildschirm wechseln gehen nur mit X11. Nach dem Herunterladen muss die Datei als ausführbar markiert werden

**🐧 Admin-Programm für Linux** (`SelfRemote-Admin-Linux.AppImage`, 64 Bit) — neu, bisher nur automatisch getestet
- Eine Datei, **nichts wird installiert**. Einmal freischalten mit einer Datei aus der Web-Oberfläche, wie beim portablen für Windows
- Der ganze Bildschirm mit Ton, Maus, Tastatur und gemeinsamer Zwischenablage für Text, dazu Vollbild und **Meine Rechner** mit Online-Anzeige
- Dateien und Befehlszeile erst, wenn die andere Person beides einzeln erlaubt hat. Mikrofon und einzelne Fenster gibt es noch nicht
- Bildschirm wechseln, einzeichnen, Nachrichten schreiben, Bild speichern, Angaben, Neustart oder Admin-Rechte anfragen und eigene Rechner aufwecken
- **Niemand kann diesen Computer darüber steuern** — es bietet nie eine Verbindung an

**📺 Hilfe-App für Android** (Handy, Tablet, TV-Box)
- Gleiche Nummer, gleiches **Erlauben** — mit dem Finger und mit der Fernbedienung bedienbar
- **Zusehen** klappt sofort; zum **Steuern** führt die App durch den einen Schalter, den Android verlangt, und schaltet ihn nach der Sitzung wieder aus
- Empfängt Text und Dateien, lässt euch **miteinander sprechen**, zeigt **einen Ordner, den die Person selbst auswählt**, gibt aber keinen Zugriff auf andere Dateien, Ton oder eine Befehlszeile
- Nachrichten in beide Richtungen, Angaben zum Gerät nach einer Frage und Einzeichnen auf dem Bildschirm, solange der Schalter zum Steuern an ist
- Geschützte Inhalte (Banking-Apps, Filme) bleiben schwarz — das bestimmt Android

**🖥️ Admin-Programm für Windows**
- **Eine portable Datei** oder ein Setup mit Startmenü-Eintrag
- **Ganzer Bildschirm** oder **einzelne Fenster**, mit Ton
- **Dateien**, **Befehlszeile** und **Zwischenablage** des anderen Computers. Dateien und Befehlszeile muss die Person dort einzeln erlauben
- **Meine Rechner**: Adressbuch mit Online-Anzeige und Verlauf der bisherigen Sitzungen
- **Dauerzugriff** auf eigene Computer als Windows-Dienst, auch am Sperrbildschirm (braucht das Setup)
- **Bildschirm wechseln**, einzeichnen, Nachrichten schreiben, Bild speichern, Angaben, Neustart oder Admin-Rechte anfragen
- Eigene Rechner im selben Netz **aufwecken**

**📱 Admin-App für Android**
- Verbinden per Nummer, Steuern per Finger, Bildschirmtastatur mit Sondertasten
- Bildschirm wechseln, einzeichnen, Nachrichten schreiben, Bild speichern, Angaben, Neustart oder Admin-Rechte anfragen und eigene Rechner aufwecken
- Adressbuch und Verlauf

**🎨 Design**
- **Hell und dunkel**, wie das System oder von Hand gewählt
- **12 Sprachen**, automatisch nach der Sprache des Systems oder Browsers: Deutsch, Englisch, Französisch, Italienisch, Spanisch, Portugiesisch, Niederländisch, Polnisch, Tschechisch, Dänisch, Schwedisch und Finnisch. Überall sonst Englisch.

<a id="de-architektur"></a>

### 🧭 Architektur

```text
  Hilfe-Programm                                 Admin-Programm
  (Windows / Mac / Linux / Android)      (Windows / Mac / Linux / Android)
        │                                             │
        │  Bild, Ton, Eingaben, Dateien (verschlüsselt)
        ├─────────────────── direkt ──────────────────┤
        │                                             │
        │         wenn es keinen direkten Weg gibt    │
        └────────►  Cloudflare Worker  ◄──────────────┘
                    · Nummern (D1)
                    · Umweg für verschlüsselte Daten
                      (Durable Object)
```

Cloudflare wird gebraucht, damit sich beide über die Nummer finden. Die Sitzung selbst läuft von Gerät zu Gerät. Nur wenn beide Netze den direkten Weg sperren, nehmen die weiterhin verschlüsselten Daten den Umweg.

| Ordner | Inhalt |
|---|---|
| `apps/windows/Hilfe` | Hilfe-Programm |
| `apps/windows/Admin` | Admin-Programm für Windows |
| `apps/macos` | Hilfe-Programm und Admin-Programm für den Mac |
| `crates/selfremote-linux` | Hilfe-Programm für Linux |
| `crates/selfremote-linux-admin` | Admin-Programm für Linux |
| `apps/windows/native` | Bildschirmaufnahme und Video in C++ |
| `crates/selfremote-core` | Verbindung, Verschlüsselung, Rechte |
| `crates/selfremote-cli` | Werkzeug für die Befehlszeile, erstellt Schlüssel und Zertifikate |
| `container` | derselbe Dienst als Container, mit Web-Oberfläche und Fernhilfe im Browser |
| `unraid` | Vorlage für Unraid |
| `worker` | Cloudflare Worker: Nummern und Umweg |
| `website` | Download-Seite |
| `tools/relay-bench` | misst den Umweg |

<a id="de-schnellstart"></a>

### 🚀 Schnellstart

SelfRemote gehört **einem Besitzer**. Für eine eigene Ausgabe gibt es zwei Wege.

**🐳 Eigener Server** — Image `ghcr.io/s3lfcod3r/selfremote:latest`, ohne selbst zu bauen. Der Schlüssel entsteht im Browser, wenn du dein Passwort festlegst:

```bash
mkdir data && sudo chown 1000:1000 data
docker run -d --name selfremote --restart unless-stopped \
  --read-only --cap-drop ALL --security-opt no-new-privileges --memory 256m \
  -p 8097:8080 -p 8098:8081 -v "$PWD/data:/data" ghcr.io/s3lfcod3r/selfremote:latest
```

Öffne gleich danach `https://<server>:8098` und lege dein Passwort fest. **Unraid:** Nimm die Vorlage [`unraid/selfremote.xml`](unraid/selfremote.xml); der Datenordner muss `99:100` gehören. Alles Weitere, vom Reverse-Proxy bis zur Bedienung am Handy → [container/README.md](container/README.md). Fertige Programme liegen unter [Releases](https://github.com/s3lfcod3r/selfremote/releases/latest): Lege sie in `/data/programs`, dein Server trägt beim Herunterladen seine Adresse ein. Direkt von GitHub geöffnet haben sie keinen Server und sagen nur das.

**☁️ Cloudflare** — mit eigenem Schlüssel und eigenem Konto:

```bash
# 1. Create your key. Keep the file secret and make a backup.
cargo run -p selfremote-cli -- admin-key init root.key

# 2. Enter the printed public half in
#    crates/selfremote-core/src/admin.rs and worker/src/admin-root.js

# 3. Publish the worker (enter your database id in wrangler.toml first)
cd worker
npm install
npx wrangler d1 create selfremote-coord-db
npx wrangler deploy
```

Trage die Adresse deines Workers in `crates/selfremote-core/src/identity.rs`, `apps/windows/Admin/Shared/SelfRemoteModels.cs` und `apps/windows/Admin/App/AppState.cs` ein und baue die Programme (siehe [Entwicklung](#de-entwicklung)). Ein Gerät freischalten:

```bash
cargo run -p selfremote-cli -- admin-key issue root.key <device key> <days> admin.cert
```

<a id="de-konfiguration"></a>

### ⚙️ Konfiguration

Die Programme brauchen keine Konfiguration. Der Worker liest diese Einstellungen aus `worker/wrangler.toml`:

| Einstellung | Pflicht | Standard | Zweck |
|---|---|---|---|
| `DB` | ja | – | D1-Datenbank für die Nummern |
| `RELAY` | ja | – | Durable Object für den Umweg |
| `REGISTER_LIMIT` | nein | 20 pro Minute | Anmeldungen je Internetadresse |
| `RELAY_LIMIT` | nein | 60 pro Minute | neue Umweg-Verbindungen je Internetadresse |
| `REVOKED` | nein | – | signierte Liste gesperrter Geräte, aus `admin-key revoke` |

<a id="de-android"></a>

### 📱 Android-Apps

Admin-App `com.selfremote.admin` (arm64) und Hilfe-App `com.selfremote.help` (arm64 und 32 Bit, auch für TV-Boxen), ab Android 8. Ihr Quellcode liegt nicht in diesem Repository; gebaut und signiert wird auf dem Computer des Besitzers, der Schlüssel verlässt ihn nie. Nach der Installation zeigt die Admin-App ihren Geräteschlüssel. Stelle dafür ein Zertifikat aus und importiere es in der App.

<a id="de-api"></a>

### 🔌 API-Übersicht

| Gruppe | Endpunkte |
|---|---|
| Anmeldung (vom Gerät signiert) | `POST /v1/register` |
| Suche (nur mit Admin-Zertifikat) | `GET /v1/resolve/:number` · `GET /v1/resolve-endpoint/:key` · `POST /v1/resolve-batch` |
| Umweg | `GET /relay` (WebSocket) · `GET /ping` |
| Status | `GET /health` |

<a id="de-sicherheit"></a>

### 🛡️ Sicherheit

- **Nur freigeschaltete Geräte**: Das Hilfe-Programm prüft das Zertifikat selbst, und der Worker beantwortet Suchen nur für zertifizierte Geräte
- Der **Hauptschlüssel** liegt weder in diesem Repository noch bei Cloudflare
- **Ende-zu-Ende verschlüsselt**; über den Umweg laufen nur verschlüsselte Daten
- Ein Gerät kann **nur sich selbst** anmelden: Seine Adresse ist sein öffentlicher Schlüssel, und jede Anmeldung ist signiert
- Einträge werden **nach spätestens drei Tagen gelöscht**, einzelne Aufrufe werden nicht protokolliert
- **Admin-Rechte** unter Windows: Ein zweiter Teil des Programms läuft nur für die Sitzung als Dienst, aus einem Ordner, den nur Administratoren ändern können. Er liefert das Bild und nimmt Maus und Tastatur an. Verbindung, Erlaubnisse und Dateien bleiben im normalen Teil. In dieser Zeit vertraut er Programmen desselben Windows-Benutzers so weit wie dem Hilfe-Programm selbst
- Das Hilfe-Programm lädt **keine fremden Bibliotheken**, die neben ihm liegen
- `scripts/check-foreign-servers.mjs` stoppt jeden Bau, der einen fremden Server ansprechen würde
- **Bewusster Kompromiss:** Die Programme sind nicht signiert, deshalb warnt Windows beim ersten Öffnen
- Was übertragen wird: [PRIVACY.md](PRIVACY.md)

Lücke gefunden? Bitte schreib an info@selfcoder.de, statt ein öffentliches Issue zu öffnen. Verlauf der Sicherheits-Updates → [CHANGELOG.md](CHANGELOG.md) (Einträge mit 🔒).

<a id="de-tech-stack"></a>

### 🧱 Tech-Stack

| Teil | Technik |
|---|---|
| Kern | Rust · iroh · quinn · rustls · str0m |
| Windows | .NET 10 · WPF · Media Foundation · Direct3D 11 |
| Mac | Swift · SwiftUI · ScreenCaptureKit · VideoToolbox |
| Linux | Rust · iced · PipeWire · X11 |
| Android | Kotlin · Jetpack Compose · JNI |
| Dienst | Node.js 24 · SQLite im Container, oder Cloudflare Workers · D1 · Durable Objects |
| Bauen | Docker · MinGW · Inno Setup auf dem eigenen Rechner, nur die Mac-Programme auf GitHub |

<a id="de-entwicklung"></a>

### 🛠️ Entwicklung

Gebaut wird alles lokal, nur die Programme für den Mac brauchen einen Mac und entstehen auf GitHub (`.github/workflows/build-macos.yml`). Der Server:

```bash
docker build -f container/Dockerfile -t selfremote-server .
sudo container/test/image.sh selfremote-server
```

Unter Windows mit Rust, dem .NET 10 SDK und den C++-Werkzeugen von Visual Studio:

```powershell
./scripts/build-help.ps1      # help program
./scripts/build-windows.ps1   # admin program
```

Tests:

```bash
cargo test -p selfremote-core
(cd worker && node --test)
(cd container && npm ci && npm test)
```

Eine Versionsnummer für alles: `node scripts/set-version.mjs 1.2.3`

<a id="de-roadmap"></a>

### 🗺️ Roadmap

- [x] Hilfe-Programm und Admin-Programm für Windows
- [x] Admin-App für Android
- [x] Eigener Dienst bei Cloudflare, keine fremden Server
- [x] Eigener Server als Container, Fernhilfe im Browser
- [x] Hilfe-App für Android-Handys, Tablets und TV-Boxen
- [x] Hilfe-Programme für Mac und Linux
- [x] Admin-Programme für Mac und Linux

<p align="right"><a href="#-deutsch">⬆ nach oben</a></p>

---

## 📄 License / Lizenz

**🇩🇪** MIT-Lizenz. SelfRemote baut auf [OpenUU](https://github.com/onekb/OpenUU) von onekb auf (ebenfalls MIT). Es ist ein eigenständiges Projekt und nutzt keinen der OpenUU-Server.

**🇬🇧** MIT License. SelfRemote is based on [OpenUU](https://github.com/onekb/OpenUU) by onekb (also MIT). It is an independent project and uses none of the OpenUU servers.

Details: [LICENSE](LICENSE)

---

<div align="center">

**SelfRemote** · part of the Self family · Teil der Self-Familie<br>
made with 🛟 for helping friends

</div>
