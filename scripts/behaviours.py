#!/usr/bin/env python3
"""Maintain docs/tools.json.

  behaviours.py add <tool> <title> < lines     add behaviours, one per line (never removes any)
  behaviours.py pass <tool> <id> <evidence>... mark as passing; evidence is test:<name> or screen:<path>
  behaviours.py fail <tool> <id> <reason>      mark as not passing, with the reason
  behaviours.py open [tool]                    list what is not passing
"""
import json, pathlib, sys

PATH = pathlib.Path(__file__).resolve().parent.parent / "docs" / "tools.json"


def load():
    return json.loads(PATH.read_text()) if PATH.exists() else {"tools": {}}


def save(data):
    PATH.write_text(json.dumps(data, indent=1, ensure_ascii=False) + "\n")


def find(data, tool, bid):
    for b in data["tools"][tool]["behaviours"]:
        if b["id"] == bid:
            return b
    sys.exit(f"no behaviour {bid} in {tool}")


def main():
    cmd, *args = sys.argv[1:]
    data = load()
    if cmd == "add":
        tool, title = args
        entry = data["tools"].setdefault(tool, {"title": title, "behaviours": []})
        known = {b["text"] for b in entry["behaviours"]}
        for line in filter(None, map(str.strip, sys.stdin)):
            if line in known:
                continue
            n = len(entry["behaviours"]) + 1
            entry["behaviours"].append(
                {"id": f"{title[0].upper()}{n:03}", "text": line, "passes": False, "evidence": []}
            )
        print(f"{tool}: {len(entry['behaviours'])} behaviours")
    elif cmd == "pass":
        tool, bid, *evidence = args
        if not evidence:
            sys.exit("evidence is required")
        b = find(data, tool, bid)
        b["passes"], b["evidence"] = True, evidence
        b.pop("reason", None)
    elif cmd == "fail":
        tool, bid, reason = args
        b = find(data, tool, bid)
        b["passes"], b["reason"] = False, reason
    elif cmd == "open":
        for tool, entry in data["tools"].items():
            if args and tool != args[0]:
                continue
            for b in entry["behaviours"]:
                if not b["passes"]:
                    print(tool, b["id"], b["text"], "|", b.get("reason", ""))
        return
    else:
        sys.exit(__doc__)
    save(data)


main()
