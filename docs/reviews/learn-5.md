# Review of Learn, round 5

## TL;DR

- Both lessons can be finished, the explanations are clear, and nothing in them can change real data.
- The biggest problem: after you press a button with the keyboard, the app forgets where you were, so pressing Enter again does nothing.
- Going back a step wipes your answers, and "Read again" opens the last page of a lesson instead of the first.
- Search (Cmd+K) does not find a lesson by its name.
- Six scores reach the bar of 4. Keyboard does not (3).

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Walked both lessons to the end (7 and 8 steps). Wrong picks explain why. Place is kept after leaving for another screen. Ways in from the left rail, Cmd+K, the sign-in page and the last welcome step all worked. Held back by findings 2 and 3. |
| Clarity | 4 | Plain words, one question per step, answers marked with icon, words and colour. Small confusion in the Spanner picture (finding 9). |
| States | 4 | Signed out, not started, part-way, finished, right and wrong answers all looked deliberate. Lessons are built in, so there is no loading or error state to see. The finished state is weak (finding 8). |
| Speed | 4 | Every step and move appeared at once. Six quick presses of Right stopped correctly at the unanswered question. |
| Keyboard | 3 | Right, Left, Tab, Enter, Space, Escape and R work, and focus is visible while it exists. Focus is lost after every Continue or answer (finding 1), and Cmd+K does not find lessons (finding 4). |
| Look | 4 | Calm and consistent at 1000x700 in light and dark, with no cut text at the normal size. Buttons move between steps, and zoomed in the layout breaks (findings 5 and 6). |
| Safety | 4 | The lessons act on nothing real. The top bar kept showing the project and "Read-only". |

## Findings

1. **Serious: focus is lost after Continue or after an answer.** Steps: open "What is Spanner?", press Tab three times to reach Continue, press Enter (or Space), then press it again. What happened: move 2 of 3 appeared, no button had focus, and the second press did nothing. The same happens after picking an answer in step 2 of "Sam can't open a file": the next Tab starts again at "All lessons". Should happen: focus stays on Continue (then Next), or on the picked answer.
2. **Medium: going back wipes answers.** Steps: in "Sam can't open a file" step 2, pick the right answer, press Right, then Left. What happened: the pick and its explanation were gone and Next was off. The same on step 5, and in the Spanner lesson when going from step 8 back to step 7. Should happen: an answered step stays answered, so going forward is one press.
3. **Medium: "Read again" opens the end of the lesson.** Steps: finish "Sam can't open a file", press Done, click that lesson in the list. What happened: it opened at "Step 7 of 7", the summary. Should happen: it starts at step 1.
4. **Medium: Cmd+K does not find a lesson.** Steps: press Cmd+K and type "Sam can", then clear and type "Spanner". What happened: the first gave "Nothing matches". The second listed tools and other things, but not "What is Spanner?". Only the word "Learn" leads there. Should happen: each lesson is found by its title and opens directly.
5. **Medium: zooming in breaks the lesson page.** Steps: at 1000x700, press Cmd+= once inside a lesson. What happened: Back and Next were cut off at the bottom edge, with no scrollbar showing that more was below (scrolling did reach them). With more steps of zoom the answers also went below the window. At the eighth step the key hint ran into the progress bar, "n of 7" was pushed off the right edge, and in the Spanner picture "new order" lay over "Server". Should happen: Back and Next stay on screen or it is obvious that you can scroll, and nothing overlaps.
6. **Small: buttons and answers move.** Steps: step through both lessons at 1000x700 and watch Back and Next. What happened: in the first lesson they sit at one height on steps 1 to 5, higher on step 6 and lower on step 7. In the Spanner lesson they drop by about 20 pixels on step 4 after answering. On the Spanner summary they jump to the middle of the window. Answer buttons also shift sideways when the picked one gains its icon. Should happen: Back and Next never move, and answers stay where they were clicked.
7. **Small: a wrong guess still opens Next.** Steps: step 2 of the first lesson, pick "The file is broken". What happened: "Not this one." appeared and Next turned on, while steps 5 and 6 keep it off after a wrong pick. Should happen: the same rule on every question, or words saying that this one is only a guess.
8. **Small: "finished" is easy to miss.** Steps: finish a lesson and go to the list. What happened: "Done" is grey text inside the description, and the tick sits inside the "Read again" button, which then looks selected. Should happen: a clear finished mark beside the lesson title.
9. **Small: the Spanner picture drops Spanner.** Steps: go to step 5 and later in "What is Spanner?". What happened: the server appears to send copies straight to Zone A, B and C, while the words say Spanner makes the copies. In step 7, second move, a "1 of 3" label floats beside Zone C without saying what is counted. Should happen: Spanner stays in the picture as the one doing the copying, and the count is explained.
10. **Small: the summary of the first lesson has one row.** Steps: go to step 7. What happened: the table leaves out the second bucket, where Sam has no access, which the lesson had just taught. Should happen: both rows, so the "on which thing" idea is visible.
11. **Small: the key hint is vague.** Steps: open a lesson and read the hint, then press Escape. What happened: it says Escape leaves, but the first press only goes to the lesson list, and the Spanner lesson's hint does not mention R to replay. Disabled Next is also very faint in dark. Should happen: "Escape: all lessons", R listed, and a disabled Next that can still be read.
12. **Small: the saved signed-out photos are out of date.** Steps: open the signed-out list photos in `docs/screens`. What happened: they show one lesson, while the running app shows two. Should happen: the photos match the app.

## What works well

- The wrong answers teach: each says why it is wrong, and nothing is punished.
- The gate picture and the step-by-step Spanner picture make two hard ideas easy to follow.
- You can read the lessons before signing in, and your place is kept.
