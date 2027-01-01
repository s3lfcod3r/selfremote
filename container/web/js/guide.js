// How to get an address, for people who do that for the first time.
import { t } from "./i18n.js";
import { html } from "./markup.js";

const WAYS = [["dns", t("Mit offenem Port")], ["tunnel", "Cloudflare-Tunnel"]];
const out = (href, text) => html`<a class="link" href="${href}" target="_blank" rel="noopener noreferrer">${text}</a>`;
const b = (text) => html`<b>${text}</b>`;
const n = (text) => html`<span class="num wrap">${text}</span>`;

/** Name of the entry and the domain it belongs to, as Cloudflare asks for them. */
function parts(address) {
  const [name, ...domain] = (address || t("remote.meine-domain.de")).split(".");
  return domain.length > 1 ? { name, domain: domain.join(".") } : { name: "@", domain: [name, ...domain].join(".") };
}

const steps = {
  dns: ({ name, domain, full }) => [
    html`Melde dich bei ${out("https://dash.cloudflare.com", "Cloudflare")} an, öffne deine Domain ${n(domain)} und gehe auf ${b("DNS")}, dann ${b(t("Eintrag hinzufügen"))}.`,
    html`Typ ${b("A")}, Name ${n(name)}, Inhalt: deine öffentliche IP-Adresse zu Hause. Ändert sie sich öfter, nimm Typ ${b("CNAME")} und trage deinen DynDNS-Namen ein.`,
    html`Schalte die Wolke auf ${b(t("Nur DNS"))} (grau). Dann verbinden sich die Geräte direkt mit dir und das Bild läuft nicht über Cloudflare.`,
    html`Gib im Router Port ${n("443")} an deinen Reverse-Proxy weiter. Nur diesen einen Port.`,
    html`Lege im Reverse-Proxy ${n(full)} an: Ziel ist dieser Server mit ${n("http")} und dem Port, der im Container auf ${n("8080")} zeigt. Schalte ${b("WebSockets")} ein und hol ein Zertifikat, zum Beispiel von Let’s Encrypt.`,
  ],
  tunnel: ({ name, domain, full }) => [
    html`Öffne bei ${out("https://dash.cloudflare.com", "Cloudflare")} ${b("Networking")}, dann ${b("Tunnels")}, und lege einen Tunnel an. Cloudflare zeigt dir einen fertigen Befehl für Docker. Starte damit den Container ${n("cloudflared")} im Heimnetz.`,
    html`Füge beim Tunnel eine Route vom Typ ${b("Published application")} hinzu: Subdomain ${n(name)}, Domain ${n(domain)}.`,
    html`Als Service-URL trägst du ${n("http://")}, die Heimnetz-Adresse dieses Servers und den Port ein, der im Container auf ${n("8080")} zeigt. Nicht ${n("localhost")}, das wäre der Tunnel selbst.`,
    html`Schalte für ${n(full)} keine Anmeldung von Cloudflare Access davor. Die Programme kommen sonst nicht durch.`,
  ],
};
const GOOD = {
  dns: t("Der beste Weg, wenn dein Anschluss eine eigene öffentliche IP-Adresse hat."),
  tunnel: t("Der Ausweg, wenn dein Anbieter dir keine eigene IP-Adresse gibt. Du musst keinen Port öffnen. Findet sich kein direkter Weg, läuft das Bild über Cloudflare. Für viel Video ist deren kostenloser Tarif nicht gedacht."),
};

export function guide(way, address) {
  const known = parts(address);
  const full = address || t("remote.meine-domain.de");
  return html`<details class="guide" id="guide"><summary>So bekommst du eine Adresse</summary>
    <p class="dim">Du brauchst eine eigene Domain, die bei Cloudflare liegt. Das kostet dort nichts extra. Wähle, was zu deinem Anschluss passt.</p>
    <div class="seg in" role="group" aria-label="Weg">${WAYS.map(([id, name]) => html`<button type="button" data-a="guide:${id}" aria-pressed="${String(id === way)}">${name}</button>`)}</div>
    <p class="dim">${GOOD[way]}</p>
    <ol>${steps[way]({ ...known, full }).map((step) => html`<li><span>${step}</span></li>`)}
    <li><span>Trage oben ${n(full)} ein und drücke „Verbindung prüfen“. Vier Haken heißen: fertig.</span></li></ol>
    <p class="dim">Die Oberfläche, in der du gerade bist, bleibt im Heimnetz. Ihren Port gibst du nie nach außen.</p></details>`;
}
