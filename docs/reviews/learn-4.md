# Review of Learn, round 4

## TL;DR

- This is a fresh review of the Learn section, a short lesson about who is allowed to do what in Google Cloud.
- It passes: every area scores 4. The lesson is clear, looks tidy in light and dark, and explains each wrong answer kindly.
- I found no serious or medium faults, only seven small ones, such as buttons that move a little on one step.
- I judged from screen photos only, so speed, movement and keyboard use were not tried.
- Nothing is urgent. The small faults can be fixed when convenient.

## How this review was done

I read `docs/reviews/README.md`, `docs/BRIEF.md` and `docs/tools/learn.md`, and opened all 90 photos in `docs/screens/learn` (light and dark, 1000 and 1440 wide). As asked, I did not run the app, read the code or read earlier reviews, although the README normally asks for the first and the third. Anything that needs the running app (key presses, the moving request, resuming after a restart) is not verified.

## Scores

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | One idea taught end to end in 7 steps: the refusal, a guess, permission, role, choosing the smallest role, a second bucket, a recap table. The list shows Not started, On step 3 of 7 and Done. Reachable from the rail, Cmd+K, the sign-in page and the welcome, also signed out. |
| Clarity | 4 | One title, one or two plain sentences and one picture per step. IAM, bucket, permission and role are each explained where first used. Every wrong pick says why. Step progress is shown as a bar and as "n of 7". |
| States | 4 | Saw nothing picked, wrong, too much and right on the choice steps, with icon, words and colour, and the three list states. Nothing is loaded, so there is no loading or failed state to judge. |
| Speed | 4 | No spinner or waiting state in any photo, and the lesson says it works offline. Response time and the request animation cannot be judged from stills. |
| Keyboard | 4 | The keys are written at the top of every step. A clear focus ring shows on "All lessons" and on the close button, in light and dark. No photo shows focus on a choice, Next, Back or Done, so that is unverified. Cmd+K finds "Learn". |
| Look | 4 | One centred column, consistent type and spacing, no nested cards, one primary button. No cut or overlapping text at either size. Dark mode is properly drawn. Small faults 1, 3 and 4 below. |
| Safety | 4 | The list says nothing here touches your projects, and no step offers an action on real data. The project and Read-only stay in the top bar when signed in. |

## Findings

1. **Small: the buttons and choices move up on step 6.** Open step 5, pick a role, press Next. On step 6, Back and Next sit at height 645 instead of 663 (both window sizes), and the choices and answer line move up by the same amount. The bucket caption is one line here and two lines on the other steps. They should stay in place, for example by reserving two lines.

2. **Small: a wrong guess still opens Next.** On step 2 pick "The file is broken". It says "Not this one" and Next turns on. On steps 5 and 6 a wrong pick keeps Next off. The tool's document only says Next waits for a pick, so this may be meant, but "Not this one" reads as "try again". Either keep Next off, or word the line as a guess that the next step will answer.

3. **Small: finished status is weak, and its icon is on the button.** Finish the lesson and look at the list. "Done" is grey text inside the description line, and a tick circle sits inside "Read again", which reads as if that button were selected. The tick, the word "Done" and a colour should sit together as the status, and the button should be plain.

4. **Small: the switched-off Next almost disappears in dark mode.** Open step 2, 5 or 6 in dark mode without the right pick. "Next" is very dim green text on a near-black ground. It should look off but stay readable.

5. **Small: the recap leaves out the second half of the lesson.** Step 7 shows one table row: Sam, Storage Object Viewer, northwind-invoices. Step 6 taught that the same role gives nothing on northwind-payroll, which is the point of "on which thing". A second row saying Sam has no role there would keep it.

6. **Small: the key hint is vague about Escape.** Every step says "Escape: leave." The tool's document says Escape goes back to the course list first and closes only from there. "Escape: all lessons" would say what happens.

7. **Small: the tool's document and the screens disagree.** `docs/tools/learn.md` gives "2 of 6" as the progress example although the lesson has 7 steps, and calls the lesson "Why can't Sam open this file?" while the screens call it "Sam can't open a file".

## What works well

- The picture carries the idea: the request stops at the door, then gets through when the right role is given.
- "Storage Admin" is shown as working but too much, with a warning sign. That teaches least privilege better than a plain "wrong".
- Explanations are short, specific and never scold.
- The picture holds its place from step to step, so the eye only has to find what changed.
