#!/usr/bin/env python3
"""Runs the real app against the fake cloud and drives it from a script. No real login, no real Google Cloud.

  scripts/drive.py scripts/drive/foundation.txt      run a script
  scripts/drive.py - < my-script.txt                 the same from standard input
  scripts/drive.py --socket                          keep both running and read commands one by one

Lines are driver commands (https://gpui-kit.com/docs/driver.md), or one of these:

  !photo <tool>/<name>       save the screen in light and dark at 1440x900 and 1000x700
  !snap <tool>/<name>        save the screen once, as it is now
  !until <seconds> <selector>   wait until an element is there; fails when it does not come
  !gone <seconds> <selector>    wait until an element is gone
  !expect <selector>         fail unless an element is there
  !fault <matches> <kind> [times [skip]]   misbehave, e.g. !fault spanner forbidden   !fault projects slow=3000
  !faults clear              behave again
  !login in|out|expired|missing     state of the made-up gcloud; before the app starts, or while it runs
  !slowlogin <seconds>       how long the made-up browser login takes, from the next start
  !project <id>              open this project at the start (only before the first other line)
  !production <id>           mark it as production from the start
  !pick <name=content>...    what "choose files" answers with, instead of the dialog of the Mac;
                             name=gs://bucket/name takes that file of the fake cloud
  !restart                   quit the app and start it again with the same settings

The screenshots go to docs/screens. Build first: scripts/build-drive.sh
"""
import json, os, re, shutil, subprocess, sys, tempfile, time, urllib.parse, urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# Another folder keeps a review undisturbed while the app is built again.
BUILT = ROOT / os.environ.get("DRIVE_BUILD", "target/drive")
SIZES = [(1440, 900), (1000, 700)]
KINDS = {"slow", "forbidden", "switched_off", "quota", "expired", "unavailable", "bad_gateway", "drop_after", "empty",
         "cut", "left_out"}


class Failed(Exception):
    pass


class Run:
    def __init__(self):
        self.dir = Path(tempfile.mkdtemp(prefix="gcloud-ui-drive-"))
        self.settings = {}
        self.gcloud = None
        self.app = None
        self.fake = subprocess.Popen([BUILT / "fakecloud", "0"], stdout=subprocess.PIPE, text=True)
        self.url = self.fake.stdout.readline().split()[-1]

    def start(self):
        if self.app:
            return
        data = self.dir / "data"
        data.mkdir(exist_ok=True)
        if self.settings and not (data / "settings.json").exists():
            (data / "settings.json").write_text(json.dumps(self.settings))
        for name in ("Downloads", "picked"):
            (self.dir / name).mkdir(exist_ok=True)
        env = dict(os.environ, GCLOUD_UI_ENDPOINT=self.url, GCLOUD_UI_DATA_DIR=str(data),
                   GCLOUD_UI_DOWNLOADS=str(self.dir / "Downloads"), GCLOUD_UI_PICK=str(self.dir / "picked"),
                   GPUI_KIT_DRIVER="stdin", GPUI_KIT_DRIVER_SIZE="1440x900")
        if self.gcloud:
            env["GCLOUD_UI_GCLOUD"] = str(self.gcloud)
            env["FAKE_GCLOUD_LOGIN_SECONDS"] = str(self.login_seconds)
            env["FAKE_GCLOUD_STATE"] = str(self.dir / "login")
        self.app = subprocess.Popen([BUILT / "gcloud-ui"], env=env, text=True,
                                    stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        self.send("frame 3")

    def quit(self):
        if self.app:
            try:
                self.app.stdin.write("quit\n")
                self.app.stdin.close()
                self.app.wait(10)
            except (BrokenPipeError, subprocess.TimeoutExpired):
                self.app.kill()
            self.app = None

    def close(self):
        self.quit()
        self.fake.terminate()
        shutil.rmtree(self.dir, ignore_errors=True)

    def send(self, line):
        self.start()
        try:
            self.app.stdin.write(line + "\n")
            self.app.stdin.flush()
        except BrokenPipeError:
            raise SystemExit("the app has stopped")
        while True:
            reply = self.app.stdout.readline()
            if not reply:
                raise SystemExit(f"the app stopped at: {line}")
            if reply.startswith("{"):
                break
        answer = json.loads(reply)
        if not answer.get("ok"):
            raise Failed(answer.get("error", reply))
        return answer

    def shoot(self, path):
        self.send(f"screenshot {path}")
        width = str(int(self.width))
        subprocess.run(["sips", "--resampleWidth", width, str(path)], capture_output=True)

    width = 1440
    login_seconds = 1

    def photo(self, name, sizes=SIZES, modes=("light", "dark")):
        path = ROOT / "docs/screens" / name
        path.parent.mkdir(parents=True, exist_ok=True)
        for w, h in sizes:
            self.send(f"resize {w} {h}")
            self.width = w
            for mode in modes:
                self.send(f"appearance {mode}")
                self.send("wait 350")
                self.shoot(f"{path}-{mode}-{w}.png")
        self.send("resize 1440 900")
        self.send("appearance light")
        self.width = 1440

    def found(self, selector):
        try:
            return any(e.get("visible") for e in self.send(f"find {selector}").get("elements", []))
        except Failed:
            return False

    def wait_for(self, seconds, selector, wanted):
        end = time.time() + float(seconds)
        while time.time() < end:
            if self.found(selector) == wanted:
                return
            self.send("wait 60")
        labels = [e["label"] for e in self.send("find role:status").get("elements", [])] if wanted else ""
        raise Failed(f"{selector} {'did not appear' if wanted else 'is still there'} {labels}")

    def control(self, method, body=None):
        data = json.dumps(body).encode() if body else None
        urllib.request.urlopen(urllib.request.Request(f"{self.url}/__faults", data=data, method=method)).read()

    def special(self, line):
        word, _, rest = line.partition(" ")
        rest = rest.strip()
        if word == "photo":
            self.photo(rest)
        elif word == "snap":
            path = ROOT / "docs/screens" / f"{rest}.png"
            path.parent.mkdir(parents=True, exist_ok=True)
            self.send("wait 350")
            self.shoot(path)
        elif word in ("until", "gone"):
            seconds, selector = rest.split(" ", 1)
            self.wait_for(seconds, selector, word == "until")
        elif word == "expect":
            if not self.found(rest):
                raise Failed(f"not there: {rest}")
        elif word == "fault":
            matches, kind, *times = rest.split()
            kind, _, value = kind.partition("=")
            if kind not in KINDS:
                raise Failed(f"kinds: {sorted(KINDS)}")
            numbered = {"slow": 2000, "left_out": 120}
            fault = {"matches": matches, "kind": {kind: int(value or numbered[kind])} if kind in numbered else kind}
            if times:
                fault["times"] = int(times[0])
            if len(times) > 1:
                fault["skip"] = int(times[1])
            self.control("POST", fault)
        elif word == "faults":
            self.control("DELETE")
        elif word == "login":
            self.gcloud = ROOT / "scripts/fake-gcloud/gcloud" if rest != "missing" else self.dir / "no-such-gcloud"
            (self.dir / "login").write_text(rest)
        elif word == "slowlogin":
            self.login_seconds = int(rest)
        elif word == "project":
            self.settings["last_project"] = rest
            self.settings.setdefault("recents", []).insert(0, rest)
        elif word == "production":
            self.settings.setdefault("projects", {})[rest] = {"production": True}
        elif word == "pick":
            shutil.rmtree(self.dir / "picked", ignore_errors=True)
            (self.dir / "picked").mkdir()
            for part in rest.split():
                name, _, content = part.partition("=")
                path = self.dir / "picked" / name
                path.parent.mkdir(parents=True, exist_ok=True)
                if content.startswith("gs://"):
                    bucket, _, object = content[5:].partition("/")
                    object = urllib.parse.quote(object, safe="")
                    media = f"{self.url}/storage.googleapis.com/storage/v1/b/{bucket}/o/{object}?alt=media"
                    ask = urllib.request.Request(media, headers={"Authorization": "Bearer made-up"})
                    path.write_bytes(urllib.request.urlopen(ask).read())
                else:
                    path.write_text(content)
        elif word == "restart":
            self.quit()
            self.start()
        else:
            raise Failed(f"unknown: !{word}")
        return {"ok": True}


def main():
    source = sys.argv[1] if len(sys.argv) > 1 else "-"
    interactive = source == "--socket"
    lines = sys.stdin if source in ("-", "--socket") else open(source)
    run, failures = Run(), 0
    try:
        for line in lines:
            line = line.strip()
            if not line or line.startswith("#"):
                continue
            try:
                answer = run.special(line[1:]) if line.startswith("!") else run.send(line)
                if interactive or re.match(r"find|windows", line):
                    print(json.dumps(answer, ensure_ascii=False), flush=True)
            except Failed as e:
                failures += 1
                print(f"FAILED {line}\n       {str(e)[:900]}", flush=True)
    finally:
        run.close()
    print(f"{failures} failed" if failures else "all lines done")
    sys.exit(1 if failures else 0)


main()
