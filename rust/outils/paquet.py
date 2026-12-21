#!/usr/bin/env python3
"""Prépare l’archive de l’aperçu Windows : application, lanceur, licences et empreinte.

usage : python outils/paquet.py <dossier de sortie> [dossier des exécutables]
Rien n’est publié : le résultat reste dans le dossier de sortie.
"""

import hashlib
import json
import subprocess
import sys
import zipfile
from pathlib import Path

RUST = Path(__file__).resolve().parent.parent
LIMIT = 40_000_000
TARGET = "x86_64-pc-windows-msvc"


def licences() -> str:
    """Licences des bibliothèques réellement liées dans l’exécutable Windows."""
    meta = json.loads(subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", TARGET],
        cwd=RUST, check=True, capture_output=True, text=True, encoding="utf-8").stdout)
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    todo = [i for i, p in packages.items() if p["name"] in ("asterelle-app", "asterelle-launcher")]
    seen = set()
    while todo:
        i = todo.pop()
        if i in seen:
            continue
        seen.add(i)
        for dep in nodes[i]["deps"]:
            if any(k["kind"] is None for k in dep["dep_kinds"]):
                todo.append(dep["pkg"])
    texts: dict[str, list[str]] = {}
    unknown = []
    for i in seen:
        p = packages[i]
        if p["source"] is None:
            continue
        name = f"{p['name']} {p['version']} ({p['license'] or 'voir le fichier'})"
        folder = Path(p["manifest_path"]).parent
        files = sorted(f for f in folder.iterdir() if f.is_file() and f.name.lower().startswith(("license", "licence", "copying", "notice", "unlicense")))
        if not files and p["license"] is None:
            unknown.append(name)
        # Sans texte joint, l’identifiant SPDX et l’adresse du code restent la référence.
        body = "\n\n".join(f.read_text("utf-8", "replace").strip() for f in files) or f"Texte non joint par ses auteurs. Code : {p['repository'] or 'crates.io'}"
        texts.setdefault(body, []).append(name)
    if unknown:
        sys.exit("Licence inconnue : " + ", ".join(sorted(unknown)))
    parts = ["Bibliothèques utilisées par Asterelle Rust Aperçu"]
    for body, names in sorted(texts.items(), key=lambda t: sorted(t[1])[0].lower()):
        parts.append("\n".join(sorted(names)) + "\n\n" + body)
    return ("\n\n" + "=" * 80 + "\n\n").join(parts) + "\n"


def main() -> None:
    out = Path(sys.argv[1])
    built = Path(sys.argv[2]) if len(sys.argv) > 2 else RUST / "target" / "release"
    version = next(l.split('"')[1] for l in (RUST / "Cargo.toml").read_text("utf-8").splitlines() if l.startswith("version"))
    out.mkdir(parents=True, exist_ok=True)
    archive = out / f"Asterelle-Rust-Apercu-{version}-x64.zip"
    with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        z.write(built / "asterelle.exe", "Asterelle.exe")
        z.write(built / "asterelle-lanceur.exe", "Lanceur.exe")
        z.writestr("Licences/Bibliotheques.txt", licences())
        for text in sorted((RUST / "crates/asterelle-ui/assets").rglob("*.txt")):
            z.write(text, f"Licences/{text.name}")
    with zipfile.ZipFile(archive) as z:
        if z.testzip():
            sys.exit("Archive illisible")
        for i in z.infolist():
            print(f"{i.file_size:>12,}  {i.filename}".replace(",", " "))
    size = archive.stat().st_size
    if size > LIMIT:
        sys.exit(f"{archive.name} pèse {size} octets, au-delà de {LIMIT}")
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    (out / "SHA256SUMS.txt").write_text(f"{digest}  {archive.name}\n", "utf-8", newline="\n")
    print(f"{archive.name} : {size / 1e6:.1f} Mo\n{digest}")


if __name__ == "__main__":
    main()
