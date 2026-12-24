#!/usr/bin/env python3
"""Checks that every passing behaviour names evidence that exists and ran, and prints one line per tool.

Run by scripts/check.sh, after the tests: it reads their output from target/check-tests.log.
"""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RUBRIC = ["Depth", "Clarity", "States", "Speed", "Keyboard", "Look", "Safety"]
MAX_ROUNDS = 4

log = ROOT / "target/check-tests.log"
passed = set()
if log.exists():
    for name in re.findall(r"^test (\S+)(?: - .*)? \.\.\. ok$", log.read_text(), re.M):
        passed.add(name.split("::")[-1])


def problem(evidence):
    kind, _, value = evidence.partition(":")
    if kind == "test":
        return None if value.split("::")[-1] in passed else f"test did not pass or does not exist: {value}"
    if kind == "screen":
        path = ROOT / value
        return None if path.is_file() and path.stat().st_size > 5000 else f"no such screenshot: {value}"
    return f"unknown kind of evidence: {evidence}"


def reviews(tool):
    """(round, path, scores) of every review, oldest first."""
    found = []
    for path in (ROOT / "docs/reviews").glob(f"{tool}-*.md"):
        number = re.fullmatch(rf"{tool}-(\d+)", path.stem)
        if not number:
            continue
        text = path.read_text()
        scores = {}
        for item in RUBRIC:
            m = re.search(rf"^\|\s*(?:\d\.\s*)?\**{item}\**\s*\|\s*\**(\d)(?:\s*/\s*5)?\**\s*\|", text, re.M | re.I)
            if m:
                scores[item] = int(m.group(1))
        found.append((int(number.group(1)), path, scores))
    return sorted(found)


ok = True
lines = []
for tool_id, tool in json.loads((ROOT / "docs/tools.json").read_text())["tools"].items():
    behaviours = tool["behaviours"]
    good = 0
    for b in behaviours:
        if not b["passes"]:
            continue
        evidence = b.get("evidence") or []
        evidence = [evidence] if isinstance(evidence, str) else evidence
        problems = [p for p in map(problem, evidence) if p] or ([] if evidence else ["no evidence"])
        for p in problems:
            print(f"      {tool_id} {b['id']}: {p}")
        good += not problems
    rounds = reviews(tool_id)
    if rounds:
        number, path, scores = rounds[-1]
        text = " ".join(f"{k} {scores.get(k, '?')}" for k in RUBRIC)
        fine = len(scores) == len(RUBRIC) and min(scores.values()) >= 4
        review = f"review {number}: {text}"
    else:
        number, fine, review = 0, False, "no review"
    status = good == len(behaviours) and fine
    note = ""
    if not status and number >= MAX_ROUNDS:
        note = " (4 review rounds done, open points in docs/HANDOVER.md)"
    ok = ok and status
    lines.append(f"{tool_id:<11} {good}/{len(behaviours)}  {review}  {'PASS' if status else 'FAIL'}{note}")
print("\n".join(lines))
sys.exit(0 if ok else 1)
