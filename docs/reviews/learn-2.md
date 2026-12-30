# Review of Learn, round 2

## TL;DR

- The lesson now teaches its idea correctly: a newcomer can follow who Sam is, why they were stopped, and which role fixes it. Most round 1 faults are fixed.
- It does not pass yet: Keyboard and Look score 3. The others score 4.
- Look: in dark mode the disabled Next and the picked answer are very faint, the picture floats below a large gap, and a key Sam lacks is drawn like a key Sam has.
- Keyboard: no photo shows focus on any button inside a lesson, so it is not proven that the lesson works without a mouse.
- Made from photos only. The app was not run, on instruction, so typing, speed and movement were not tried.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Looked through all six steps, both wrong roles, the right role and the closing table. The three ideas (who, what, on which thing) are shown, tried and summed up. Coming back shows "On step 3 of 6" with "Go on". |
| Clarity | 4 | Step counter, one short heading and one or two sentences per step, Back and Next in place. IAM is spelled out. A few lines are wrong or clumsy (findings 2, 5, 7, 10). |
| States | 4 | Not started, halfway, done, nothing picked, wrong pick, right pick and signed out are all designed. Nothing is loaded, so there is no loading or failure state. |
| Speed | 4 | Not measured: photos only. Nothing on screen waits for anything. |
| Keyboard | 3 | The lesson header now says "Arrow keys: next and back. Escape: all lessons." The only focus ring in any photo is on the close button of the list (finding 1). Not tried. |
| Look | 3 | Calm, one type family, nothing cut off at either size, light and dark. Weak states in dark, a large empty gap and unclear drawings (findings 3, 4, 6, 8, 9). |
| Safety | 4 | The list says nothing touches your projects, and nothing seen offers a change. The project and "Read-only" stay visible. |

## Round 1 faults

| Round 1 | Now |
|---|---|
| 1. Nothing is given to Sam | Mostly fixed: "Given to Sam, on this bucket", card above Sam. See finding 3. |
| 2. The bigger role looked like less | Fixed. |
| 3. A wrong guess was never corrected | Fixed: step 3 says "Sam was not allowed". |
| 4. The barrier was unreadable | Fixed: a door with "checks every request". See finding 9. |
| 5. Missing key drawn as a held key | Words fixed, drawing not. See finding 3. |
| 6. Back and Next moved | Fixed (step 6 differs by about 3 pixels). |
| 7. Praise contradicted the picture | Fixed. |
| 8. Bucket looked like a waste bin | File name fixed, shape still reads as a bin. See finding 8. |
| 9. Wrong role looked approved | Fixed: neutral border and an amber warning. |
| 10. No way onward at the end | Fixed: "Done" is the main button. |
| 11. Keyboard help invisible | Fixed for arrows and Escape. |
| 12. Untaught words in the choices | Fixed, one clumsy phrase left (finding 10). |
| 13. List said nothing about the lesson | Mostly fixed: IAM spelled out, "About 2 minutes". |

## Findings

1. **Medium. Keyboard use inside a lesson is not shown.** Steps: open the list-focused photos, then every step photo. Happened: the focus ring appears only on the list's close button. No photo shows it on Start or Go on, an answer, Back, Next, Done or "All lessons", and none shows "Learn" in Cmd+K. The header hint does not mention Tab or Enter, which the answers need. Should: photos of focus on an answer and on Next, in light and dark, and the hint should say how to pick an answer from the keyboard.

2. **Medium. The lesson shows a grant that Google Cloud would refuse.** Steps: step 5, pick "BigQuery Data Viewer". Happened: the card reads "Given to Sam, on this bucket". As far as I know, a BigQuery role cannot be given on a storage bucket. A newcomer learns that any role can be put on any thing. Should: either say "This role is for tables, so it cannot be used on a bucket" without claiming it was given, or use a storage role that does not let Sam read.

3. **Medium. A key Sam does not have looks like a key Sam has.** Steps: steps 3 and 4. Happened: the key is filled in success green, the same as on the granted card at step 5. Only the small grey caption says Sam lacks it. The card sits in the middle above the door, then jumps over Sam at step 5, with no line to Sam or to the bucket. Should: draw it as missing (grey outline, dashed card) until it is given, and visibly join the given role to Sam.

4. **Medium. In dark mode the disabled Next and the picked answer nearly disappear.** Steps: step 2 in dark, before and after answering; step 5 with a wrong role in dark. Happened: the disabled Next is dark green on black and hard to read. The picked answer differs from the others only by a slightly lighter grey. The same pick is faint in light. Should: a readable disabled button, and a clear mark on the picked answer (icon or strong border in the right or wrong colour).

5. **Medium. "Right. Yes." is said twice over.** Steps: step 2, pick "Sam is not allowed to". Happened: "Right. Yes. Google Cloud says no unless something says yes." This is the lesson's first moment of success and it reads as a mistake. Should: "Right. Google Cloud says no unless something says yes."

6. **Medium. The page is split by empty space.** Steps: steps 1 and 2 at 1440×900 and 1000×700. Happened: about 200 pixels of nothing lie between the sentence and the picture, while the answers sit tight under the picture's captions and Next sits near the bottom edge at the smaller size. The heading and the picture read as two unrelated things. Should: keep heading, picture and answers together as one group, with the spare space below.

7. **Small. "Delete everything" says too much.** Steps: step 5, pick "Storage Admin". Happened: "Sam can now delete everything. Too much." The role was given on one bucket, which is the lesson's "on which thing". Should: "Sam can now delete the files and the bucket itself. Too much."

8. **Small. The bucket still reads as a waste basket.** Steps: any step. Happened: a tapered tub with paper sticking out. Should: a shape that does not look like rubbish, such as the storage icon the app already uses in its left rail, enlarged.

9. **Small. Marks in the picture are unexplained.** Steps: steps 1 to 5. Happened: the closed door's handle is a tiny dash that looks like a stray mark. A red dot (the request) is on the line at step 1, is gone at steps 2 to 4, and returns at step 5. Should: a clear handle, and a dot that stays at the door while Sam is stopped.

10. **Small. "Sam is not allowed to" is an unfinished phrase.** Steps: step 2. Should: "Sam has no permission" or "Sam is not allowed to read it".

11. **Small. The list and the end say little about what comes around the lesson.** Steps: open Learn, then finish the lesson. Happened: the list gives a time but no number of steps. "Done" goes back to the list, with no way to see real access in the IAM tool. Should: "6 steps, about 2 minutes", and a quiet "See who has access in IAM" on the last step.

12. **Small. Some evidence is out of date.** Steps: compare the files in `docs/screens/learn/` with `docs/tools/learn.md`. Happened: `components-7600.png` and `components-8700.png` show the old gate, bin and green card. `components.png` shows other components, so no current photo shows the lesson pieces on the Components screen. The tool's document still calls step 3 "Each action needs its own key". Should: take the photos again and update the title.

## What works well

- One story with one person and one file, carried through all six steps.
- Trying a wrong role shows what it would let Sam do, and never punishes.
- "Give the smallest role that works", with the Who, Can do what, On which thing table, is a good thing to leave with.
- Ways in are where a newcomer looks: left rail, sign-in page and the last welcome step, and the lesson list opens signed out.
