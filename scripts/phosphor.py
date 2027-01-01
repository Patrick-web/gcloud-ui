#!/usr/bin/env python3
"""Copies the Phosphor icons that the app uses, under the names that the toolkit asks for.

  npm pack @phosphor-icons/core && tar xzf phosphor-icons-core-*.tgz
  scripts/phosphor.py package

It writes crates/app/assets/phosphor/*.svg and crates/app/src/ui/phosphor.rs. An icon is two-tone, unless
its line names another weight: arrows and signs have no inside to tint.
"""
import sys
from pathlib import Path

ICONS = """
archive archive | archive-restore box-arrow-up | arrow-down arrow-down:regular | arrow-left arrow-left:regular
arrow-right arrow-right:regular | arrow-up arrow-up:regular | arrow-up-down arrows-down-up:regular
asterisk asterisk:regular | ban prohibit | blocks squares-four | book-open book-open | bookmark bookmark-simple
bot robot | braces brackets-curly:regular | building-2 buildings | calendar calendar-blank | case-sensitive text-aa:regular | chart-column chart-bar
check check:bold | chevron-down caret-down:bold | chevron-left caret-left:bold | chevron-right caret-right:bold
chevron-up caret-up:bold | chevrons-up-down caret-up-down:bold | circle-check check-circle | circle-slash prohibit-inset
circle-user user-circle | circle-x x-circle | clock clock | cog gear-six | columns-3 columns | copy copy | copy-plus copy-simple
corner-down-right arrow-elbow-down-right:regular | credit-card credit-card | crosshair crosshair | database database
delete backspace | download download-simple:regular | ellipsis dots-three:bold | external-link arrow-square-out | eye eye | eye-off eye-slash
file file | file-braces file-code | file-code file-code | file-music file-audio | file-pen note-pencil
file-spreadsheet file-csv | file-text file-text | film film-strip | folder folder | gauge gauge | folder-down tray-arrow-down
folder-kanban folders | folder-open folder-open | globe globe-simple | hourglass hourglass-medium | image image
inbox tray | mail envelope-simple | mail-x envelope-open | radio broadcast | send paper-plane-tilt | info info | key-round key | keyboard keyboard | link link-simple:regular | layers stack | list list-bullets:regular
list-clock clock-counter-clockwise | list-filter funnel-simple:regular | list-video queue | list-x funnel-simple-x:regular
loader spinner:regular | loader-circle circle-notch:regular | lock lock-simple | lock-open lock-simple-open
package package | palette palette | maximize-2 arrows-out-simple:regular | maximize arrows-out:regular | minimize-2 arrows-in-simple:regular | minimize arrows-in:regular
minus minus:regular | monitor monitor | moon moon | network tree-structure | panel-left sidebar-simple | panel-right square-split-horizontal
pause pause | pencil pencil-simple | pin push-pin | pin-off push-pin-slash | pencil-line pencil-simple-line | play play | plus plus:regular | power-off power:regular
refresh-cw arrows-clockwise:regular | replace swap | rotate-ccw arrow-counter-clockwise:regular | rotate-cw arrow-clockwise:regular | save floppy-disk
search magnifying-glass | search-x file-magnifying-glass | server hard-drives | settings gear | settings-2 sliders-horizontal
shield-alert shield-warning | shield-check shield-check | sigma sigma:regular | circle-question-mark question | square square | square-check check-square | square-terminal terminal-window | star star
sun sun | table-2 table | terminal terminal:regular | trash trash | triangle-alert warning | undo-2 arrow-u-up-left:regular
upload upload-simple:regular | user user | user-x user-minus | users users | wand-sparkles magic-wand | whole-word text-t:regular | wifi-off wifi-slash
workflow flow-arrow | x x:bold | zoom-in magnifying-glass-plus | zoom-out magnifying-glass-minus
calendar-clock calendar-dots | circle-stop stop-circle | corner-down-left arrow-elbow-down-left:regular
file-question-mark file-magnifying-glass | mouse-pointer-click cursor-click | rocket rocket-launch | ruler ruler
scroll-text scroll | shield-question-mark shield-warning | table table
"""

root = Path(__file__).resolve().parent.parent
source, to = Path(sys.argv[1]), root / "crates/app/assets/phosphor"
pairs = sorted(p.split() for line in ICONS.strip().splitlines() for p in line.split("|"))
to.mkdir(parents=True, exist_ok=True)
rows = []
for name, icon in pairs:
    icon, _, weight = icon.partition(":")
    weight = weight or "duotone"
    file = icon if weight == "regular" else f"{icon}-{weight}"
    (to / f"{name}.svg").write_text((source / "assets" / weight / f"{file}.svg").read_text() + "\n")
    rows.append(f'    ("{name}", include_bytes!("../../assets/phosphor/{name}.svg")),\n')
(to / "LICENSE").write_text((source / "LICENSE").read_text())
(root / "crates/app/src/ui/phosphor.rs").write_text(
    "//! Written by `scripts/phosphor.py`: the Phosphor icons, under the names that the toolkit asks for.\n\n"
    "pub const ICONS: &[(&str, &[u8])] = &[\n" + "".join(rows) + "];\n")
print(len(rows), "icons")
