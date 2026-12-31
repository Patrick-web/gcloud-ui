# Learn

## TL;DR

- A place in the app that teaches Google Cloud to someone who knows nothing about it, in short written lessons.
- Eight courses. Each lesson is one page you scroll, with questions to try. It works without a login.
- It never reads or changes anything in Google Cloud. The names in the lessons are invented.
- A lesson has its diagrams in the text, the course's lessons on the left and "On this page" on the right.

## How it works

- The lessons are the Markdown files in `../courses/`. `../courses/README.md` gives the courses their lessons and order. They are packed into the app when it is built (`crates/core/build.rs`), and read by `crates/core/src/learn/written.rs`.
- The course list is `crates/core/lessons/courses.toml` (names, one line, picture, "After this course you can").
- A lesson page, in the middle: title, where it stands and how long it takes, its parts, "Done", sources. Left: "All lessons" and the course as a tree of folders, one for each level, finished lessons ticked, long names wrapped. Right: the parts of the page with the one being read marked, nothing else. The head is the course, level, number and reading time in the accent colour, then the title. The text is 16/28, chapter headings 24/32, the title 36/40 (the sizes of nuxt.com/docs, used in lessons only). The middle column fills the room between the sides, up to 948px. Every course has a picture of its own, and the course page starts with it (no line above).
- In narrower windows the right side goes first, then the left; "All lessons" moves above the title.
- "Your turn": pick an answer, read why, pick again if you like.
- Diagrams: each `> **Diagram` line of a lesson has a drawing in `crates/core/lessons/diagrams/<course>.txt` (format in `crates/core/src/learn/draw.rs`), drawn by `crates/app/src/ui/diagram.rs`. A core test fails when a drawing is missing, leaves its board, covers words or clips an icon.
- Each drawing stands where the lesson text has its `> **Diagram` line. A part's answer shows as "?" until its questions are answered.
- The part at the top of the window is remembered. Escape goes back to the course, then closes Learn.
- Ways in: "Learn" at the foot of the left rail, Cmd+K (also "Learn: <course or lesson>"), the sign-in page and the welcome.

## Next

An independent review of the written lessons and their diagrams.

## History

The first version was a click-through player with two lessons (`learn-plan.md`, reviews 1 to 6). The user replaced it with written lessons on 2026-12-31. Downloading lessons stays only an idea: GitHub as the one source, no network code.
