# Learn

## TL;DR

- A place in the app that teaches Google Cloud to someone who knows nothing about it, in short written lessons.
- Eight courses. Each lesson is one page you scroll, with questions to try. It works without a login.
- It never reads or changes anything in Google Cloud. The names in the lessons are invented.
- The diagrams are not shown yet.

## How it works

- The lessons are the Markdown files in `../courses/`. `../courses/README.md` gives the courses their lessons and order. They are packed into the app when it is built (`crates/core/build.rs`), and read by `crates/core/src/learn/written.rs`.
- The course list is `crates/core/lessons/courses.toml` (names, one line, picture, "After this course you can").
- A lesson page: "All lessons", title, where it stands and how long it takes, its parts, sources, "Done".
- "Your turn": pick an answer, read why, pick again if you like.
- The part at the top of the window is remembered. Escape goes back to the course, then closes Learn.
- Ways in: "Learn" at the foot of the left rail, Cmd+K (also "Learn: <course or lesson>"), the sign-in page and the welcome.

## Next

Diagrams beside the text, as in the approved mock-up: the part being read is lit, a button hides the picture, and in a narrow window it stands above the text.

## History

The first version was a click-through player with two lessons (`learn-plan.md`, reviews 1 to 6). The user replaced it with written lessons on 2026-12-31. Downloading lessons stays only an idea: GitHub as the one source, no network code.
