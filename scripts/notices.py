#!/usr/bin/env python3
"""Writes THIRD-PARTY.txt: the licence texts of everything built into the app.

    python3 scripts/notices.py out/THIRD-PARTY.txt
"""
import json
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
NAMES = re.compile(r"^(licen[sc]e|copying|notice|copyright|unlicense)", re.IGNORECASE)


def built_in():
    """The crates that end up in the app, on any of the three systems."""
    data = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--locked"], cwd=ROOT, text=True, encoding="utf-8"))
    packages = {p["id"]: p for p in data["packages"]}
    nodes = {n["id"]: n for n in data["resolve"]["nodes"]}
    ours = set(data["workspace_members"])
    seen = set()
    todo = [i for i in ours if packages[i]["name"] == "gcloud-ui"]
    while todo:
        current = todo.pop()
        if current in seen:
            continue
        seen.add(current)
        for dep in nodes[current]["deps"]:
            # Neither what only tests use, nor what only runs while building.
            if any(k["kind"] is None for k in dep["dep_kinds"]):
                todo.append(dep["pkg"])
    return sorted((packages[i] for i in seen - ours), key=lambda p: (p["name"], p["version"]))


def texts(folder):
    files = sorted(f for f in folder.rglob("*") if f.is_file() and NAMES.match(f.name)
                   and len(f.relative_to(folder).parts) <= 2 and f.suffix not in (".rs", ".py"))
    return [(f.relative_to(folder).as_posix(), f.read_text(encoding="utf-8", errors="replace")) for f in files]


def main(out):
    # The same text is shared by hundreds of packages: each one is written once, under the names that use it.
    shared = {}
    listed = []
    font = ROOT / "crates/app/assets/fonts"
    for name in ("OFL.txt", "TRADEMARKS.md"):
        keep(shared, "Google Sans Flex (font)", (font / name).read_text(encoding="utf-8"))
    for package in built_in():
        name = f"{package['name']} {package['version']}"
        source = package.get("repository") or "https://crates.io/crates/" + package["name"]
        files = texts(pathlib.Path(package["manifest_path"]).parent)
        listed.append(f"{name} | {package.get('license') or 'see the text'} | {source}")
        for _, text in files:
            keep(shared, name, text)
    parts = ["GCloud UI is built from the work of others.\n",
             "Every package built into it, with its licence and where its source is.",
             "A package without a licence text of its own is under the standard text of the licence named here.\n",
             *listed]
    for text, users in shared.values():
        parts.append(f"\n{'=' * 72}\n{', '.join(users)}\n\n{text}")
    parts.append(f"\n{'=' * 72}\nThe MIT licence, for packages that name it and carry no text\n\n{standard_mit()}")
    target = pathlib.Path(out)
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text("\n".join(parts) + "\n", encoding="utf-8")
    print(f"{target}: {len(listed)} packages, {len(shared)} texts, {target.stat().st_size // 1024} KB")


def keep(shared, name, text):
    text = text.strip()
    # Differences of line breaks and spaces don't make it another licence.
    _, users = shared.setdefault(" ".join(text.split()), (text, []))
    if name not in users:
        users.append(name)


def standard_mit():
    """The words of our own licence, without our name."""
    text = (ROOT / "LICENSE").read_text(encoding="utf-8")
    return "Copyright (c) the authors of the package" + text[text.index("\n\nPermission"):].rstrip()


if __name__ == "__main__":
    main(sys.argv[1])
