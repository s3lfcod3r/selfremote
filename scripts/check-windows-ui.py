"""Prüft die Windows-Oberfläche: Übersetzungen vollständig, Farbpaletten gleich, keine unbekannten Farbnamen."""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
APP = ROOT / "apps/windows/Admin"
HELP = ROOT / "apps/windows/Hilfe"
CORE = ROOT / "crates/selfremote-core/src"
CJK = re.compile(r"[\u4e00-\u9fff]")
LITERAL = re.compile(r'"((?:[^"\\]|\\.)*)"')
ANDROID_ONLY = {"local_adb.rs"}


def read(path: Path) -> str:
    return path.read_text(encoding="utf-8-sig")


def core_messages():
    for path in sorted(CORE.rglob("*.rs")):
        if path.name in ANDROID_ONLY or "test" in path.name:
            continue
        code = read(path).split("#[cfg(test)]\nmod ")[0]
        for number, line in enumerate(code.splitlines(), 1):
            if line.strip().startswith("//"):
                continue
            for text in LITERAL.findall(line):
                if CJK.search(text):
                    yield f"{path.name}:{number}", text


def fixed_start(text: str) -> str:
    """Fester Anfang der Meldung, ohne Platzhalter und ohne 'connect failed:'."""
    text = text.removeprefix("connect failed: ")
    text = re.sub(r"^\{\w*\}", "", text)
    return text.split("{")[0]


def main() -> int:
    errors = []
    table = read(APP / "Shared/Localization.cs")
    german = set(re.findall(r'\["([^"]+)"\]\s*=', read(APP / "Shared/L10n/L10n_de.cs")))
    known = set(re.findall(r'\["([a-z][\w.]+)"\]\s*=', table.split("> Strings = new(")[1]))

    for place, text in core_messages():
        if fixed_start(text) not in table:
            errors.append(f"Kernmeldung ohne Übersetzung: {place}: {text}")
    errors += [f"Deutscher Text fehlt: {key}" for key in sorted(known - german)]

    def palette(name):
        return set(re.findall(r'x:Key="(\w+)"', read(APP / f"Views/{name}.xaml")))

    dark, light = palette("PaletteDark"), palette("PaletteLight")
    errors += [f"Farbe nur in einer Palette: {key}" for key in sorted(dark ^ light)]

    names = {"L_" + key.replace(".", "_") for key in known}
    for path in sorted(APP.rglob("*.xaml")):
        source = read(path)
        for key in set(re.findall(r"\{DynamicResource (\w+)\}", source)) - dark - names:
            errors.append(f"Unbekannter Name in {path.name}: {key}")
        for key in set(re.findall(r"\{StaticResource (\w+)\}", source)) & dark:
            errors.append(f"Farbe wechselt nicht mit in {path.name}: {key}")
    for path in sorted(HELP.glob("*.xaml")):
        source = read(path)
        for key in set(re.findall(r"\{DynamicResource (\w+)\}", source)) - dark:
            errors.append(f"Unbekannte Farbe in Hilfe/{path.name}: {key}")
        for color in re.findall(r'(?:Background|Foreground|BorderBrush|Fill|Stroke)="(#\w+)"', source):
            errors.append(f"Feste Farbe in Hilfe/{path.name}: {color}")
    for path in sorted(APP.rglob("*.cs")):
        for key in set(re.findall(r'(?:ThemeManager\.(?:Brush|DrawingColor)|DiagBrush)\("(\w+)"\)', read(path))) - dark:
            errors.append(f"Unbekannte Farbe in {path.name}: {key}")

    print("\n".join(errors) or f"OK: {len(known)} Texte, {len(dark)} Farben")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
