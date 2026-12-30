> 🇬🇧 **English version:** [below](#english)

# SelfRemote-Dienst bei Cloudflare

Ein Worker mit zwei Aufgaben: Er vergibt die neunstelligen Nummern, und er leitet verschlüsselte Daten weiter, wenn zwei Geräte keinen direkten Weg finden.

| Datei | Aufgabe |
|---|---|
| `src/index.js` | verteilt die Aufrufe, löscht alte Einträge |
| `src/register.js` | Anmeldung: Gerät weist sich aus und bekommt seine Nummer |
| `src/admin-lookup.js` | Suche: nur mit Admin-Zertifikat |
| `src/relay.js` | Umweg für verschlüsselte Daten |
| `src/limit-key.js` | fasst Internetadressen für die Bremse zusammen |
| `src/blake3-derive.js` | Prüfsumme für die Anmeldung am Umweg |
| `src/admin-root.js` | öffentlicher Teil des Hauptschlüssels |

Testen: `node --test` · Veröffentlichen: `npx wrangler deploy`

<a id="english"></a>

# SelfRemote service at Cloudflare

One worker with two jobs: it hands out the nine-digit numbers, and it passes encrypted data on when two devices find no direct way.

| File | Job |
|---|---|
| `src/index.js` | routes the requests, deletes old entries |
| `src/register.js` | registration: a device proves its identity and gets its number |
| `src/admin-lookup.js` | lookup: only with an admin certificate |
| `src/relay.js` | detour for encrypted data |
| `src/limit-key.js` | groups internet addresses for the rate limit |
| `src/blake3-derive.js` | checksum for signing in to the detour |
| `src/admin-root.js` | public half of the root key |

Test: `node --test` · Publish: `npx wrangler deploy`
