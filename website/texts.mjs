// All words of the download page. The name of the helping person appears nowhere.
export const TEXTS = [
  {
    file: "index.html", lang: "de", otherFile: "en.html", otherLang: "en", otherName: "English",
    title: "SelfRemote Hilfe: Fernhilfe für deinen Computer",
    heading: "Hilfe am Computer, während ihr telefoniert",
    lead: "Öffne das Programm und lies die Nummer am Telefon vor. Die Person, die dir hilft, sieht dann deinen Bildschirm, sobald du es erlaubst.",
    download: "SelfRemote Hilfe herunterladen",
    facts: (f) => `Für Windows 10 und 11 (64 Bit), Version ${f.version}, ${f.size} MB. Kostenlos, ohne Installation.`,
    altReady: "Das Programm zeigt eine neunstellige Nummer",
    altAsk: "Das Programm fragt: Fernhilfe erlauben?",
    steps: [
      ["Öffnen", "Lade das Programm herunter und öffne es. Installiert wird nichts."],
      ["Nummer vorlesen", "Lies die neun Ziffern am Telefon vor."],
      ["Erlauben", "Das Programm fragt dich. Erst nach deinem Klick auf „Erlauben“ geht es los."],
    ],
    warnTitle: "Nur, wenn du selbst um Hilfe gebeten hast",
    warn: [
      "Ruft dich jemand unerwartet an und will auf deinen Computer, leg auf. Banken, Microsoft und die Polizei verlangen so etwas nicht.",
      "Lass dich auch nicht dazu bringen, während der Fernhilfe dein Online-Banking zu öffnen.",
    ],
    controlTitle: "Du behältst die Kontrolle",
    control: [
      "Du entscheidest, ob die andere Person nur zusehen oder auch Maus und Tastatur benutzen darf. Gibst du die Steuerung frei, kann sie auch Dateien öffnen und die Befehlszeile benutzen.",
      "Solange jemand verbunden ist, siehst du ein kleines Fenster mit dem Knopf „Beenden“.",
      "Nach dem Beenden gilt die Nummer nicht mehr.",
      "Mit diesem Programm kann niemand andere Computer steuern. Verbinden können sich nur Geräte, die der Anbieter freigeschaltet hat.",
    ],
    privacyTitle: "Datenschutz",
    privacy: [
      "Bild, Ton, Eingaben und Dateien gehen verschlüsselt von Gerät zu Gerät. Klappt der direkte Weg nicht, leitet Cloudflare die verschlüsselten Daten weiter und kann sie nicht lesen.",
      "Damit deine Nummer funktioniert, speichert ein Dienst bei Cloudflare den Namen deines Computers, seine Internet- und Netzwerkadressen und einen Schlüssel. Alles davon wird nach spätestens drei Tagen gelöscht.",
      "Es gibt keine Werbung, keine Statistik und kein Benutzerkonto.",
    ],
    removeTitle: "Wieder entfernen",
    remove: "Schließe das Programm und lösche die heruntergeladene Datei. Entpackte Programmteile bleiben im Ordner für temporäre Dateien. Du kannst sie über „Einstellungen, System, Speicher, Temporäre Dateien“ entfernen.",
    checkTitle: "Datei prüfen",
    check: "Die echte Datei hat diese Prüfsumme (SHA-256):",
    signingTitle: "Warnung von Windows", signing: signingDe,
    sourceTitle: "Quelltext",
    source: (url) => `SelfRemote ist freie Software unter der MIT-Lizenz und baut auf <a href="https://github.com/onekb/OpenUU">OpenUU</a> auf. Der <a href="${url}">Quelltext</a> steht auf GitHub.`,
    imprint: "Impressum", sitePrivacy: "Datenschutz dieser Webseite",
  },
  {
    file: "en.html", lang: "en", otherFile: "index.html", otherLang: "de", otherName: "Deutsch",
    title: "SelfRemote Help: remote help for your computer",
    heading: "Computer help while you are on the phone",
    lead: "Open the program and read the number out on the phone. The person helping you sees your screen as soon as you allow it.",
    download: "Download SelfRemote Help",
    facts: (f) => `For Windows 10 and 11 (64-bit), version ${f.version}, ${f.size} MB. Free, no installation.`,
    altReady: "The program shows a nine-digit number",
    altAsk: "The program asks: Allow remote help?",
    steps: [
      ["Open", "Download the program and open it. Nothing gets installed."],
      ["Read out the number", "Read the nine digits out on the phone."],
      ["Allow", "The program asks you. Nothing starts until you click “Allow”."],
    ],
    warnTitle: "Only if you asked for help yourself",
    warn: [
      "If somebody calls you out of the blue and wants access to your computer, hang up. Banks, Microsoft and the police do not ask for this.",
      "Do not let anybody talk you into opening your online banking during remote help either.",
    ],
    controlTitle: "You stay in control",
    control: [
      "You decide whether the other person may only watch or also use mouse and keyboard. If you share control, they can also open files and use the command line.",
      "While somebody is connected you see a small window with an “End” button.",
      "Once it has ended, the number no longer works.",
      "Nobody can use this program to control other computers. Only devices approved by the provider can connect.",
    ],
    privacyTitle: "Privacy",
    privacy: [
      "Picture, sound, input and files travel encrypted from device to device. If there is no direct way, Cloudflare passes the encrypted data on and cannot read it.",
      "To make your number work, a service at Cloudflare stores the name of your computer, its internet and network addresses and a key. All of this is deleted after three days at the latest.",
      "There are no ads, no statistics and no user account.",
    ],
    removeTitle: "Removing it",
    remove: "Close the program and delete the downloaded file. Unpacked program parts stay in the folder for temporary files. You can remove them under “Settings, System, Storage, Temporary files”.",
    checkTitle: "Checking the file",
    check: "The genuine file has this checksum (SHA-256):",
    signingTitle: "Windows warning", signing: signingEn,
    sourceTitle: "Source code",
    source: (url) => `SelfRemote is free software under the MIT License and is based on <a href="https://github.com/onekb/OpenUU">OpenUU</a>. The <a href="${url}">source code</a> is on GitHub.`,
    imprint: "Legal notice (German)", sitePrivacy: "Privacy of this website (German)",
  },
];

// The program is not signed, so Windows warns when it is opened for the first time.
function signingDe() {
  return [
    "Das Programm ist nicht signiert. Windows zeigt deshalb beim ersten Öffnen eine Warnung.",
    `Verantwortlich für das Programm ist <a href="https://github.com/s3lfcod3r">s3lfcod3r</a>.`,
  ];
}
function signingEn() {
  return [
    "The program is not signed, so Windows shows a warning when you open it for the first time.",
    `<a href="https://github.com/s3lfcod3r">s3lfcod3r</a> is responsible for the program.`,
  ];
}
