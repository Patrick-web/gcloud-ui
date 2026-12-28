#!/usr/bin/env python3
"""Proves that tests notice broken code: breaks one thing at a time in a copy and expects a named test to fail.

  scripts/mutate.py scripts/mutants/foundation.toml [part of a test name]

Each entry names a file, the text to find (once), what to put there, and the tests that must fail.
"""
import subprocess, sys, tomllib, tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
COPY = Path(tempfile.gettempdir()) / "gcloud-ui-mutants"

subprocess.run(["mkdir", "-p", COPY / "target"], check=True)
if not (COPY / "target/debug").exists():
    # A clone on APFS takes no time and no space.
    subprocess.run(["cp", "-c", "-R", ROOT / "target/debug", COPY / "target/debug"], check=True)
subprocess.run(["rsync", "-a", "--delete", "--exclude=/target", "--exclude=/.git", "--exclude=/docs/screens",
                f"{ROOT}/", f"{COPY}/"], check=True)

only = sys.argv[2] if len(sys.argv) > 2 else ""
missed = 0
for m in tomllib.loads(Path(sys.argv[1]).read_text())["mutant"]:
    if not any(only in t for t in m["tests"]):
        continue
    path = COPY / m["file"]
    original = path.read_text()
    if original.count(m["find"]) != 1:
        print(f"STALE   {m['file']}: found {original.count(m['find'])} times: {m['find']!r}")
        missed += 1
        continue
    path.write_text(original.replace(m["find"], m["replace"]))
    package = {"core": "cloud-core", "gcp": "cloud-gcp", "app": "gcloud-ui", "fakecloud": "fakecloud"}[Path(m["file"]).parts[1]]
    package = m.get("package", package)
    for test in m["tests"]:
        # The same features as scripts/test.sh, so that the app is not built a second time for this.
        features = ["--features", "driver"] if package == "gcloud-ui" else []
        run = subprocess.run(["cargo", "test", "-q", "-p", package, *features, "--", test], cwd=COPY, text=True, capture_output=True)
        out = run.stdout + run.stderr
        if "could not compile" in out:
            print(f"INVALID {test}: the change does not compile\n" + "\n".join(l for l in out.splitlines() if l.startswith("error"))[:400])
            missed += 1
        elif run.returncode == 0:
            print(f"MISSED  {test}: still passes after breaking {m['file']}: {m['find']!r}")
            missed += 1
        else:
            print(f"caught  {test}", flush=True)
    path.write_text(original)
print(f"{missed} not caught" if missed else "every break was caught")
sys.exit(1 if missed else 0)
