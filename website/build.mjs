// Builds the download page: node website/build.mjs <SelfRemote-Hilfe.exe> <output folder>
import { createHash } from "node:crypto";
import { cpSync, copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { TEXTS } from "./texts.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const [exe, out] = process.argv.slice(2);
if (!exe || !out) throw new Error("usage: build.mjs <exe> <output folder>");

const program = readFileSync(exe);
const project = readFileSync(join(here, "../apps/windows/Hilfe/Hilfe.csproj"), "utf8");
const facts = {
  sha256: createHash("sha256").update(program).digest("hex"),
  size: Math.round(program.length / 1e6),
  version: /<Version>(.+?)<\/Version>/.exec(project)[1],
};
const FILE = "SelfRemote-Hilfe.exe";
const SOURCE = "https://github.com/s3lfcod3r/selfremote";

const picture = (name, alt, loading) => `<picture class="window">
        <source srcset="light-${name}.webp" media="(prefers-color-scheme: light)">
        <img src="dark-${name}.webp" width="648" height="${{ bereit: 733, fragt: 718 }[name]}" alt="${alt}" loading="${loading}">
      </picture>`;

const page = (t) => `<!DOCTYPE html>
<html lang="${t.lang}">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>${t.title}</title>
  <meta name="description" content="${t.lead}">
  <link rel="icon" href="schild.png">
  <link rel="alternate" hreflang="${t.otherLang}" href="${t.otherFile}">
  <link rel="stylesheet" href="seite.css">
</head>
<body>
  <header class="page top">
    <img src="schild.png" width="35" height="35" alt="">
    <span class="mark">Self<b>Remote</b></span>
    <nav><a href="${t.otherFile}" lang="${t.otherLang}">${t.otherName}</a></nav>
  </header>
  <main class="page">
    <div class="start">
      <div>
        <h1>${t.heading}</h1>
        <p class="quiet">${t.lead}</p>
        <a class="get" href="${FILE}" download>${t.download}</a>
        <p class="quiet facts">${t.facts(facts)}</p>
      </div>
      ${picture("bereit", t.altReady, "eager")}
    </div>
    <ol class="steps">
      ${t.steps.map(([h, p]) => `<li><h3>${h}</h3><p>${p}</p></li>`).join("\n      ")}
    </ol>
    <section>
      <div class="warn">
        <h2>${t.warnTitle}</h2>
        ${t.warn.map((p) => `<p>${p}</p>`).join("\n        ")}
      </div>
    </section>
    <section class="pair">
      ${picture("fragt", t.altAsk, "lazy")}
      <div class="pair-text">
        <h2>${t.controlTitle}</h2><br>
        <ul>${t.control.map((p) => `<li>${p}</li>`).join("")}</ul>
      </div>
    </section>
    <section class="texts">
      <div id="privacy"><h2>${t.privacyTitle}</h2>${t.privacy.map((p) => `<p>${p}</p>`).join("")}</div>
      <div><h2>${t.removeTitle}</h2><p>${t.remove}</p>
        <h2>${t.checkTitle}</h2><p>${t.check}</p><code>${facts.sha256}</code></div>
      <div id="signing"><h2>${t.signingTitle}</h2>${t.signing().map((p) => `<p>${p}</p>`).join("")}</div>
      <div><h2>${t.sourceTitle}</h2><p>${t.source(SOURCE)}</p></div>
    </section>
  </main>
  <footer class="page">
    <a href="https://selfcoder.de/impressum/">${t.imprint}</a>
    <a href="https://selfcoder.de/datenschutz/">${t.sitePrivacy}</a>
  </footer>
</body>
</html>
`;

mkdirSync(out, { recursive: true });
cpSync(join(here, "static"), out, { recursive: true });
copyFileSync(exe, join(out, FILE));
for (const t of TEXTS) writeFileSync(join(out, t.file), page(t));
writeFileSync(join(out, "_headers"), `/*
  Content-Security-Policy: default-src 'none'; img-src 'self'; style-src 'self'; font-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'
  Strict-Transport-Security: max-age=31536000
  X-Content-Type-Options: nosniff
  X-Frame-Options: DENY
  Referrer-Policy: no-referrer
  Permissions-Policy: camera=(), microphone=(), geolocation=()
`);
console.log(`${out}: version ${facts.version}, ${facts.size} MB, sha256 ${facts.sha256}`);
