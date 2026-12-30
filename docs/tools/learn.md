# Learn

## TL;DR

- A new place in the app that teaches Google Cloud to someone who knows nothing about it, in short lessons with pictures.
- The first lesson is "Why can't Sam open this file?". It takes about two minutes and works without a login.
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

- **The course list:** the course "IAM: who can do what", with its one lesson and where you are in it. No "coming soon".
- **A lesson:** progress ("2 of 6"), a title, one or two short sentences, the picture, the choices if the step has any, one line that answers a choice, then "Back" and "Next".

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
| Escape | Back to the course list, then close |

## Changes and their safety

None. The only thing written is the step you are on, in the app's own settings.

## Left out

More lessons and courses, "What is this?" links from the tools into lessons, reviewing later, practice on real tool screens.
