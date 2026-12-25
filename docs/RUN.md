# How to run the build

## Start a session without your Google login

```sh
cd ~/Development/personal/gcloud-ui
mkdir -p ~/.gcloud-ui-empty
CLOUDSDK_CONFIG=~/.gcloud-ui-empty caffeinate -is claude --permission-mode auto
```

`CLOUDSDK_CONFIG` points gcloud at an empty folder, so nothing the agent runs can reach your real projects by default. `caffeinate` stops the Mac from sleeping; keep it plugged in with the lid open. Docker must be running.

## Carry on with Antigravity

```sh
cd ~/Development/personal/gcloud-ui
mkdir -p ~/.gcloud-ui-empty
CLOUDSDK_CONFIG=~/.gcloud-ui-empty caffeinate -is agy --no-server --mode auto
```

`--no-server` matters: a shared server that is already running may still know your real Google login. Then paste:

```
Read AGENTS.md, docs/BRIEF.md in full, docs/HANDOVER.md and docs/PROGRESS.md. Then continue Cloud Storage with the first unfinished step under "Next steps" in docs/HANDOVER.md, following the loop in AGENTS.md exactly. Work on one group of behaviours at a time: failing test, code, all tests and lint, photos that you open and look at, evidence, commit. Do not stop to ask. After each group, show the output of the tests and of git status, then start the next. If your context runs low, update docs/PROGRESS.md and commit before anything else.
```

For the review, start a **new** session the same way and paste:

```
You are an independent reviewer of the Cloud Storage tool. Read docs/reviews/README.md and follow it. Do not read the code or docs/PROGRESS.md, and change no file except docs/reviews/storage-<round>.md.
```

## Run 1: foundation, Spanner and Cloud Storage

Paste this into the session:

```
/goal Build stages 0 and 1 of docs/BRIEF.md (foundation, Spanner, Cloud Storage), following that brief exactly, including its seven steps per tool, its safety rules and its rule never to stop and ask. Start by reading docs/BRIEF.md in full, then docs/PROGRESS.md and docs/tools.json if they exist; read all three again after any context compaction. The goal is met only when the latest messages show all of these: (1) the full closing summary of scripts/check.sh, run after the last code change, with PASS for foundation, spanner and storage; (2) for each of the three, the path of its latest independent review by a fresh subagent, with every rubric score quoted and all of them 4 or higher, or 4 review rounds recorded with what is still open; (3) docs/HANDOVER.md exists and lists every behaviour still not passing; (4) git status is clean. Claims without that output shown do not count. Otherwise stop after 150 turns, with docs/PROGRESS.md and docs/HANDOVER.md up to date.
```

## Run 2: the other tools

First use the app yourself, and put corrections in a "Lessons from run 1" section at the end of `docs/BRIEF.md`. Start a new session the same way, then paste:

```
/goal Build stages 2 and 3 of docs/BRIEF.md, one tool at a time in the listed order, following that brief exactly, including its seven steps per tool, its safety rules, its rule never to stop and ask, and its "Lessons from run 1". Start by reading docs/BRIEF.md in full, then docs/PROGRESS.md and docs/tools.json; read all three again after any context compaction. Match the quality of the finished Spanner and Cloud Storage tools. The goal is met only when the latest messages show all of these: (1) the full closing summary of scripts/check.sh, run after the last code change, with PASS for every tool in stages 0 to 3; (2) for each tool in stages 2 and 3, the path of its latest independent review by a fresh subagent, with every rubric score quoted and all of them 4 or higher, or 4 review rounds recorded with what is still open; (3) docs/HANDOVER.md exists and lists every behaviour still not passing; (4) git status is clean. Claims without that output shown do not count. Otherwise stop after 300 turns, with docs/PROGRESS.md and docs/HANDOVER.md up to date. Finishing fewer tools properly is better than touching all of them.
```

## While it runs

- `/goal` on its own shows the turns, the tokens spent and why it isn't finished yet. `/goal clear` stops it.
- `docs/PROGRESS.md` says what it is doing, and `docs/screens/` holds the latest screenshots.
- If the session closes, run the same start command with `--continue` added. The goal comes back with its turn count reset.
