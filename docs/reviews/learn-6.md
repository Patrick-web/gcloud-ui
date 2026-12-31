# Learn, review 6

## TL;DR

- The two lessons teach well, resume where you stopped, and finishing one is now clearly shown.
- Without a mouse you cannot open the Spanner course at all: the course list at the side cannot be reached from the keyboard.
- Going back still wipes your answers, "Read again" still opens the last page, and search still does not find a lesson.
- Keyboard scores 2 and States scores 3, so Learn does not pass yet.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Both written lessons finished; choices change the picture and explain why. Start, leave, restart the app, continue on step 3 of 8 all worked. |
| Clarity | 4 | Plain sentences, clear right and wrong lines, clear "done" and "on step 3 of 8". The key hint is vague. |
| States | 3 | Answers lost on going back, a finished lesson reopens at its end, Learn opens on IAM while Spanner is half done. |
| Speed | 4 | Pages and steps appeared at once, also when switching courses and lessons quickly. |
| Keyboard | 2 | A whole course is out of reach. Arrow keys drop focus. At large zoom the focused choice is off screen. |
| Look | 4 | Calm and consistent in light, dark and at 1000x700. Buttons move between steps; text collides at large zoom. |
| Safety | 4 | The project, "Read-only" and the production marking stay visible. Nothing in a lesson touches the project; signed out works. |

## Findings

1. **Serious. The keyboard cannot reach another course.** Cmd+K, "learn", Enter, then Tab all the way round. Focus goes Close, Start, the rail, the top bar and back. No course row (IAM, Spanner, Logs) is ever focused, and Up and Down do nothing. Cmd+K "spanner" offers no course or lesson. So the Spanner course cannot be opened, and a Spanner lesson left half way cannot be continued. Expected: the course list is a Tab stop, arrows move in it, Enter opens a course.

2. **Medium. Going back wipes answers.** Lesson 1, step 2: pick "Sam is not allowed to open it", press Right, then Left. Nothing is picked and Next is off. Same in Spanner: on step 8 press Left; step 7 is blank and Next is off. Expected: the pick, its reply and Next stay.

3. **Medium. "Read again" opens the end.** Finish lesson 1 with "Done", then press "Read again". It opens on "7 of 7". Expected: step 1.

4. **Medium. Learn forgets which course you were in.** Spanner lesson to step 3, Escape, Escape, then "Learn" on the rail. It opens IAM, and the side list says Spanner "0 of 5 lessons done" with no sign that a lesson is under way. The same after a restart. Expected: open the course last read, or mark the one in progress.

5. **Medium. Search does not find a lesson.** Cmd+K "Sam can": "Nothing matches. Try fewer letters." Cmd+K "spanner": tool, instances, roles and an account, no lesson. Expected: courses and lessons are found by name.

6. **Medium. Arrow keys drop focus.** Spanner lesson, Tab three times to "Continue", press Right. Nothing is focused any more, so Space and Enter no longer act on the button. Tab then starts again at "All lessons". (Pressing the button with Enter or Space keeps focus.) Expected: focus stays on the Continue or Next button.

7. **Small. Large zoom hides what you are choosing.** Window 1000x700, lesson 1, step 2, Cmd+= five times, Tab twice. The focused choice "The file is broken" is below the window and the page does not scroll to it; Enter picks it unseen. Back and Next are also below, with no hint that the page scrolls (it does). The key hint runs into the progress bar. In the Spanner lesson, "my orders" overlaps "Server". Expected: scroll to the focused button and wrap the header.

8. **Small. Buttons move between steps.** On the Spanner summary, Back and Done sit about 270 points higher than Back and Next on the steps before (1440x900). On Spanner step 4 the choices and picture shift when the reply appears. Picked buttons grow an icon and push their neighbours. Expected: fixed places.

9. **Small. A wrong guess still opens Next.** Lesson 1, step 2, pick "The file is broken": "Not this one", yet Next is on. On step 5 a wrong pick keeps it off. This may be meant, but it reads as two different rules.

10. **Small. Tab leaves the lesson for the rail.** In a lesson, Tab past the last button: focus goes to the rail, which opens over the page. Right arrow then does nothing. Expected: an obvious way round within the lesson first.

11. **Small. The side list highlights a course that does not open.** Click "Cloud Storage" (Coming soon): nothing opens, but the row lights up on hover, so two rows look chosen. Expected: no hover on rows that do not open.

12. **Small. Pages that promise more than they hold.** "Logs" opens a full page with "0 of 2 lessons done", no written lesson and nothing to press. The ticks under "After this course you can" look like things already achieved, even at 0 lessons done. Expected: "Coming soon" for Logs, and plain bullets.

13. **Small. Left over from review 5.** The hint "Arrows: next, back. Tab and Enter: choose. Escape: leave." does not say where Escape goes, and leaves out R for replay. From Spanner step 5 on, the picture shows zones but no longer names Spanner. The label "1 of 3" on step 7 is unexplained (seen in the saved photos). Lesson 1's summary table has one row.

## What works well

- Fixed since review 5: a picked answer keeps focus, a finished lesson is clearly marked, and the saved photos are current.
- Resume works across a restart, with "on step 3 of 8" and a "Continue" button.
- The Spanner zone picture teaches by doing: cut one zone and it saves, cut two and it refuses.
- The course pages are clear about what is written and what is not, and hold up in dark and at 1000x700.
- All ways in worked by mouse: the rail, Cmd+K "learn", the sign-in page and the last welcome step.
