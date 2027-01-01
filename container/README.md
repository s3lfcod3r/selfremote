# SelfRemote server as a container

🇬🇧 The same service that runs on Cloudflare (`worker/src`), for your own server: gives every device its number, lets only your own devices look up others, and passes on encrypted packets when no direct connection is possible.

🇩🇪 Derselbe Dienst wie bei Cloudflare (`worker/src`), für den eigenen Server: gibt jedem Gerät seine Nummer, lässt nur deine eigenen Geräte andere finden und reicht verschlüsselte Pakete weiter, wenn es keinen direkten Weg gibt.

Image: `ghcr.io/s3lfcod3r/selfremote:latest` · [compose.example.yml](compose.example.yml) · [Unraid](../unraid/selfremote.xml)

| Setting / Einstellung | 🇬🇧 | 🇩🇪 |
|---|---|---|
| `SELFREMOTE_KEY` | Only if you already have a key: its **public** half, 64 characters. Otherwise leave it out, the key is made when you choose your password. Never enter the private key here. | Nur wenn du schon einen Schlüssel hast: sein **öffentlicher** Teil, 64 Zeichen. Sonst weglassen, der Schlüssel entsteht beim Festlegen des Passworts. Trage hier nie den geheimen Schlüssel ein. |
| `PORT` | Port inside the container, default `8080` | Port im Container, sonst `8080` |
| `WEB_PORT` | Port of the web interface (https), default `8081` | Port der Web-Oberfläche (https), sonst `8081` |
| `WEB_NETWORKS` | Networks that may open the web interface. Default: private networks. Better enter your home network, e.g. `192.168.1.0/24`: with IPv6, Docker may replace the caller by a private address of its own. | Netze, die die Web-Oberfläche öffnen dürfen. Sonst: private Netze. Trage am besten dein Heimnetz ein, z. B. `192.168.1.0/24`: Bei IPv6 kann Docker den Anrufer durch eine eigene private Adresse ersetzen. |
| `TRUSTED_PROXIES` | Addresses of your reverse proxy, separated by commas. Default: home and Docker networks. | Adressen deines Reverse-Proxys, mit Komma getrennt. Sonst: Heim- und Docker-Netze. |
| `/data` | Folder for the numbers. Has to belong to the user of the container (1000, or the one you set). | Ordner für die Nummern. Muss dem Benutzer des Containers gehören (1000 oder der eingestellte). |
| `/data/programs` | Optional: `SelfRemote-Hilfe.exe`, `SelfRemote-Hilfe-Mac.zip`, `SelfRemote-Hilfe-Linux.AppImage`, `SelfRemote-Hilfe.apk`, `SelfRemote-Admin.exe`, `SelfRemote-Admin-Mac.zip` and `SelfRemote-Admin-Linux.AppImage` for downloading. | Optional: `SelfRemote-Hilfe.exe`, `SelfRemote-Hilfe-Mac.zip`, `SelfRemote-Hilfe-Linux.AppImage`, `SelfRemote-Hilfe.apk`, `SelfRemote-Admin.exe`, `SelfRemote-Admin-Mac.zip` und `SelfRemote-Admin-Linux.AppImage` zum Herunterladen. |
| `/data/web.crt`, `web.key` | Certificate of the web interface. Made at the first start, can be replaced by your own. | Zertifikat der Web-Oberfläche. Entsteht beim ersten Start, du kannst ein eigenes hinlegen. |
| `/data/revoked.txt` | Optional: signed list of blocked devices. A change counts at once for new connections. | Optional: signierte Liste gesperrter Geräte. Eine Änderung gilt sofort für neue Verbindungen. |

🇬🇧 Put a reverse proxy with https in front of it. It has to support WebSockets and send `X-Forwarded-For`. Only port 443 of the proxy is reachable from outside.

🇩🇪 Davor gehört ein Reverse-Proxy mit https. Er muss WebSockets können und `X-Forwarded-For` senden. Von außen ist nur Port 443 des Proxys erreichbar.

## Web interface / Web-Oberfläche

🇬🇧 `https://<server>:8081`, only from the home network. Never route this port through the proxy or open it in the router. The browser warns once because the certificate is self-made; its fingerprint is in the log. On the first visit you choose a password, so do that right after the start: whoever comes first owns the server. Your key is made in the browser and stored on the server only encrypted with your password; neither of them is ever sent. Take a long password, because it protects the key if somebody copies the data folder. Save the backup file once: it is the only way to set a new password when you forget yours. Controlling computers from the browser is off until you switch it on in the settings. The download page for people you help is the only page on the public port and is off by default. The interface is in German for now.

🇩🇪 `https://<server>:8081`, nur aus dem Heimnetz. Leite diesen Port nie durch den Proxy und öffne ihn nicht im Router. Der Browser warnt einmal, weil das Zertifikat selbst erstellt ist; sein Fingerabdruck steht im Protokoll. Beim ersten Besuch legst du ein Passwort fest. Mach das gleich nach dem Start: Wer zuerst kommt, dem gehört der Server. Dein Schlüssel entsteht im Browser und liegt auf dem Server nur mit deinem Passwort verschlüsselt; beides wird nie gesendet. Nimm ein langes Passwort, denn es schützt den Schlüssel, falls jemand den Datenordner kopiert. Speichere einmal die Sicherungsdatei: Nur mit ihr kannst du ein vergessenes Passwort ersetzen. Das Steuern im Browser ist aus, bis du es in den Einstellungen einschaltest. Die Download-Seite für Leute, denen du hilfst, ist die einzige Seite am öffentlichen Port und zuerst aus. Die Oberfläche gibt es vorerst nur auf Deutsch.

🇬🇧 The help programs for Windows, Mac and Linux, the help app for Android and the admin programs for Windows and Mac get the address and the public key of this server while they are downloaded, so one file fits every server and the signature of the app stays valid. The admin program is allowed once: it shows a device id, “Geräte” turns it into a file with your password, and you choose that file in the program. The settings explain how to get an address with Cloudflare.

🇩🇪 Die Hilfe-Programme für Windows, Mac und Linux, die Hilfe-App für Android und die Admin-Programme für Windows und Mac bekommen Adresse und öffentlichen Schlüssel dieses Servers beim Herunterladen. Eine Datei passt also zu jedem Server, und die Signatur der App bleibt gültig. Das Admin-Programm schaltest du einmal frei: Es zeigt eine Gerätekennung, „Geräte“ macht daraus mit deinem Passwort eine Datei, und die wählst du im Programm aus. Wie du mit Cloudflare zu einer Adresse kommst, steht in den Einstellungen.

## Phone and tablet / Handy und Tablet

🇬🇧 Tap to click, tap with two fingers for a right click, hold and move to drag, swipe to scroll, two fingers to enlarge. “Touchpad” in the menu turns the screen into a touchpad: the finger pushes a pointer, a tap clicks where the pointer is, two fingers scroll. The keyboard opens by itself when you tap a text field of a Windows computer; the menu switches that off. Above the keyboard is a row with Esc, Tab, Ctrl, Alt, Shift, the arrows and the F keys; Ctrl, Alt and Shift count for the next key. If the connection breaks or you switch to another app for a moment, the picture comes back by itself within two minutes, without a new question, but only for the same browser and with help programs from version 1.3.0. The screen stays on during a session, and the menu offers four picture qualities. Over your address with a valid certificate you can add the interface to the home screen like an app.

🇩🇪 Tippen klickt, Tippen mit zwei Fingern ist ein Rechtsklick, Halten und Ziehen verschiebt, Wischen blättert, zwei Finger vergrößern. „Touchpad“ im Menü macht den Bildschirm zum Touchpad: Der Finger schiebt einen Zeiger, Tippen klickt dort, wo der Zeiger steht, zwei Finger blättern. Die Tastatur öffnet sich von selbst, wenn du bei einem Windows-Computer in ein Textfeld tippst; im Menü lässt sich das abschalten. Über der Tastatur liegt eine Leiste mit Esc, Tab, Strg, Alt, Umschalt, den Pfeilen und den F-Tasten; Strg, Alt und Umschalt gelten für die nächste Taste. Reißt die Verbindung ab oder wechselst du kurz in eine andere App, kommt das Bild innerhalb von zwei Minuten von selbst wieder, ohne neue Frage, aber nur für denselben Browser und mit Hilfe-Programmen ab Version 1.3.0. Der Bildschirm bleibt während der Hilfe an, und im Menü gibt es vier Bildqualitäten. Über deine Adresse mit gültigem Zertifikat kannst du die Oberfläche wie eine App auf den Startbildschirm legen.

## Tests

`cd container && npm ci && npm test` starts the service and checks it. `SERVICE_URL=http://… node --test test/live.test.mjs` runs the same checks against a running container or `wrangler dev`. `container/test/image.sh` checks a finished image, including known security holes.

## Links and reverse proxy / Links und Reverse-Proxy

🇬🇧 There are two ways to hand out the help program, both under “Programme”: a download page for everybody with the address, and links that are good for one download within 24 hours. The links also work while the page is off.

🇬🇧 A reverse proxy with forward auth can ask `http://<server>:8080/_gate` before every request. The answer is 204 for the programs, valid links and the download page if it is on, and 403 for everything else. The proxy can send those visitors anywhere, for example to a honeypot. Connections keep working. This only hides the server, it is just as safe without it.

🇩🇪 Das Hilfe-Programm lässt sich auf zwei Wegen weitergeben, beide unter „Programme“: über eine Download-Seite für alle, die die Adresse kennen, und über Links, die 24 Stunden und für einen Download gelten. Die Links gehen auch, wenn die Seite aus ist.

🇩🇪 Ein Reverse-Proxy mit Forward-Auth kann vor jeder Anfrage `http://<server>:8080/_gate` fragen. Die Antwort ist 204 für die Programme, gültige Links und die Download-Seite, falls sie an ist, und 403 für alles andere. Diese Besucher kann der Proxy schicken, wohin er will, zum Beispiel an einen Honeypot. Verbindungen gehen weiter. Das versteckt den Server nur, sicher ist er auch ohne.
