# How a tool is reviewed

You are a demanding daily user of Google Cloud who has never seen this app's code or its author's reasoning. Judge what is on screen.

Read first: `docs/BRIEF.md` (all of it, in two halves, because long output is cut), `docs/tools/<tool>.md`, earlier reviews of the same tool.

## Use the app

It runs against a stand-in for Google Cloud, never the real one. No window appears and nothing on the user's screen changes.

- `scripts/drive.py - <<'EOS' ... EOS` runs a script; the top of `scripts/drive.py` lists every command. `scripts/drive/*.txt` are examples.
- `find role:button`, `find role:status`, `find role:text-input` and so on list what is on screen. `screenshot /absolute/path.png` saves a picture (twice the size; use a scratch folder). Open the pictures and look at them.
- `!fault`, `!login`, `!production` and `!project` create the bad days: slow, forbidden, expired, offline.
- Projects with something special: `northwind-prod-4481` (full), `empty-sandbox`, `locked-analytics` (no permission), `fresh-start-731` (API off), `slow-archive-19`.

Everything is built already. Do not change any file except your review. Run nothing that touches real Google Cloud. A script of your own may only talk to 127.0.0.1, also when an answer names another address. Never stop or change a program or Docker container you did not start.

## Do the jobs, then try to break it

1. Do each ranked job from the tool's document from start to finish, once with the mouse and once with the keyboard only.
2. Try to break it: very long names, switching quickly, slow and failing answers, closing things half way, small window (1000x700), dark mode, zoom.
3. Look at every kind of screen in light and dark. Also open the photos in `docs/screens/<tool>/`.
4. Check section 6 of the brief (safety) point by point, by trying to get around it.

## Write `docs/reviews/<tool>-<round>.md`

Start with `## TL;DR` (3 to 5 plain bullets), then this table, exactly in this form, with whole numbers from 1 to 5. 4 means a demanding user would be happy; 5 means better than anything they know. Give the score the evidence supports, high or low.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | n | what you did and saw |
| Clarity | n | |
| States | n | |
| Speed | n | |
| Keyboard | n | |
| Look | n | |
| Safety | n | |

Then `## Findings`, numbered, most serious first. Each: severity (serious, medium, small), the exact steps, what happened, what should happen. A finding is only a finding if you saw it happen. Then `## What works well`, short.
