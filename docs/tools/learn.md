# Learn

## TL;DR

- A new place in the app that teaches Google Cloud to someone who knows nothing about it, in short lessons with pictures.
- The first lesson is "Sam can’t open a file". It takes about two minutes and works without a login.
- It never reads or changes anything in Google Cloud. Sam, the file and the bucket are invented.

The plan is `learn-plan.md`, approved by the user. Where it and `../DESIGN.md` differ, `DESIGN.md` wins.

## The jobs, ranked

1. **Understand one idea.** "Who can do what, on which thing", before meeting the real screens.
2. **Try it.** Choose a role and see what it lets somebody do.
3. **Come back.** Leave in the middle and go on from the same step.

## What the web console and Google's courses do, and where it wastes time

- The words arrive before the idea: "principal", "binding", "policy".
- Courses are long videos or long pages, and need an account.
- Nothing lets a beginner try a wrong choice and see what happens.

## Screens and how you move between them

- **The page of a course:** the courses stand in a list at the side, each with how many lessons are done. The page has the course's name, one line and a picture with no words, its lessons as a route from top to bottom, and "After this course you can". A planned lesson says "Not written yet" and has no button; a course with no lessons yet says "Coming soon" and does not open. The first lesson still to do has the one filled button.
- **A lesson:** progress ("2 of 7"), a title, one or two short sentences, the picture, the choices if the step has any, one line that answers a choice, then "Back" and "Next".

Ways in: "Learn" at the foot of the left rail, "Learn" in Cmd+K, "Learn the basics" on the sign-in page and on the last step of the welcome.

## Two layouts that were weighed

1. **One column (chosen).** Words above, picture in the middle, choices below. The eye moves one way, and it fits the smallest window.
2. **Words left, picture right.** Rejected: the eye goes back and forth, and the picture gets half the width.

## The seven steps

| Step | Title | What happens |
|---|---|---|
| 1 | Sam can't open a file | A request travels to the gate and stops |
| 2 | What is your guess? | One of three answers. "Next" waits for a pick |
| 3 | Sam was not allowed | One key appears |
| 4 | Keys come in bunches | A frame named as a role (Storage Admin) with its keys |
| 5 | Now you fix it | Give one of three roles. Only the smallest that works goes on |
| 6 | And another bucket? | The same role does nothing on a second bucket |
| 7 | Keep this one idea | The answer as a table, "Done" (back to the lessons) and "Start again" |

## The second lesson: What is Spanner?

Eight steps, drawn on a board, built from the agreed mock-up in `docs/mocks/learn-spanner/`. A step is a few small moves; "Continue" shows the next one. Whoever says a sentence has a bubble beside them; a sentence that is nobody's stands above the picture under "Meanwhile". Questions stand above the picture. Only those taking part have colour. Right and left arrows move, R plays the move again. A bubble has a pointer only when it points straight at its speaker.

Different from the mock-up: the app's theme and font (the mock-up was dark with the system font), and Space does not go on, because it presses the focused button.

## Courses

`crates/core/lessons/courses.toml` is the one list of courses and of their lessons, written and planned. A course has one of three pictures (`ui/cover.rs`), painted by the app.

## Lessons as files

Each lesson is a TOML file in `crates/core/lessons/`, packed into the app. It has steps; a step has moves and choices; a move has a sentence, who says it, who is lit and a list of picture pieces. Lesson 1 uses the gate picture, lesson 2 the board (900 by 360). `every_lesson_file_holds_together` refuses a missing piece, a question without a right answer and text that is too long.

## Downloads (planned, not built)

Lessons and their pictures would come from this repository on GitHub and nothing else: a release asset holding the lesson files and a list with each one's version and SHA-256. The app would fetch the list only when asked or with the update check, verify the sum, run the same checks as the tests, and keep a lesson that fails them out. The packed lessons stay the fallback, so Learn always works offline. A lesson can only use pictures and movements the app already knows, and the list says the lowest app version it needs.

## States

- Nothing is loaded, so there is no loading, failed or empty state.
- A step with a choice has: nothing picked, a wrong pick, the right pick.
- A wrong pick is never punished: pick again as often as you like.

## Keyboard

| Key | Does |
|---|---|
| Right arrow | Next step, when "Next" can be pressed |
| Left arrow | The step before |
| Tab, Enter or Space | Choose and press buttons |
| Escape | Back to the page of the course, then close |

## Changes and their safety

None. The only thing written is the step you are on, in the app's own settings.

## Left out

More lessons and courses, "What is this?" links from the tools into lessons, reviewing later, practice on real tool screens.
