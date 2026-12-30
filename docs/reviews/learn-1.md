# Learn: review, round 1

## TL;DR

- The words are short and plain, and the one-column screen is calm and readable in both themes and both sizes.
- The picture never shows the main idea, that somebody is **given** something on one thing. Keys and roles float above a barrier and are never connected to Sam.
- Some of what is taught is wrong or left unsaid: the praise for the right role says "nothing more" while showing two abilities, the bigger role looks like it lacks one, and a wrong guess is never put right.
- Not good enough yet: Depth, Clarity, Keyboard and Look are below 4.

This review was made from the brief, the tool's document and the photos in `docs/screens/learn/` only. The app was not run, on instruction, so nothing about clicking, typing, timing or trying to break it was tested. Speed, Keyboard and Safety are judged on very little.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 3 | All six steps, the three answers at step 5 and one wrong guess at step 2 are photographed. Trying a wrong role and seeing the result is a real step up from reading. But "who", the first third of the one idea, is never shown (finding 1), and the lesson has two faults in what it teaches (2, 3). |
| Clarity | 3 | "a person", "a bucket, a folder for files", "a role" and "Google calls it a permission" are very good. A newcomer still has to guess what the thin rectangle, the two small squares and the floating key mean (1, 4, 5). |
| States | 4 | Nothing picked, wrong pick and right pick are all designed, each with icon, words and colour. "Not started" and "Done" are on the list, also when signed out. A half-finished lesson on the list and a right guess at step 2 have no photo. |
| Speed | 4 | Nothing is loaded, by design. Not measured: photos only. |
| Keyboard | 3 | No photo shows a focused choice or button, and no screen shows that the arrow keys or Escape do anything (11). The keys in the document were not tested. |
| Look | 3 | Consistent type, tokens and dark mode. The buttons under the picture jump from step to step (6), the barrier looks like a stray shape (4), and about 40% of the large window is empty below while the picture floats in the middle. |
| Safety | 4 | No control here changes anything, and the list says "nothing here touches your projects". Section 6 could not be tried from photos. |

## Findings

1. **Serious. The picture never gives anything to Sam.** Steps 3 to 6 (`step-3-*`, `step-4-*`, `step-5-*`, `step-6-*`): the key and the role card sit above the barrier, in the same place, whether Sam has them or not. Step 4 shows Storage Object Viewer over a red cross, step 5 shows the same card over a green tick. A newcomer would read the card as what the gate asks for, or as a sign on the gate. The words "who can do what, on which thing" have no "who" and no "on which thing" in the picture. Expected: the key or role visibly goes to Sam (held by them, or a line "Sam has: ..." under their figure), tagged with the bucket it is given on; before step 5 it is visibly missing from Sam.

2. **Serious. The bigger role looks like it cannot do what the smaller one can.** Step 5, pick Storage Object Viewer, then Storage Admin. Viewer lists "See the list of files" and "Read a file". Admin lists "Read a file", "Delete a file", "Delete the bucket", with no "See the list of files". The real Storage Admin includes listing. A beginner learns that roles are separate sets to mix, and "smallest" cannot be seen by comparing. Expected: Admin shows everything Viewer has plus more (same order, then "and more").

3. **Serious. A wrong guess at step 2 is never corrected.** Step 2, pick "The file is broken". The line says "Not this one. The file is fine. Other people can read it." and "Next" turns green (`step-2-answered-*`). Press it: step 3 says "Each action needs its own key" and never says "Sam had no permission". The person can leave the question not knowing the answer, and the jump from "stopped" to "keys" is unexplained. Expected: step 3 opens with the answer ("Sam had no permission. Each action needs its own."), or "Next" waits for the right pick as at step 5.

4. **Medium. The barrier and the open barrier do not read as anything.** Steps 1 to 4: a thin empty rectangle with a cross. It has no label, and the words never say "gate", "door" or "lock" (only "Still locked" in one answer). Open (`step-5-right-*`, `step-6-*`), it becomes two small squares that look like two unticked checkboxes under a tick. The other two things in the picture are labelled; this one, which is the point of the lesson, is not. Expected: a shape that reads as a door or gate, closed and open, with a caption such as "Google Cloud checks here".

5. **Medium. Steps 2 and 3 add almost nothing to the picture.** Step 2 is step 1 without the red dot. Step 3 adds one small "Read a file" label floating with no line to Sam, the gate or the file. A newcomer cannot tell whether that key is there or missing: it is green, the colour used for success, above a red cross. Expected: draw the missing key as missing (outline, at the gate or by Sam, "Sam doesn't have it").

6. **Medium. "Back" and "Next" move as you go.** At 1440×900 "Next" is at y≈533 on steps 1, 3 and 4, ≈557 on step 2, ≈595 once an answer shows (it jumps under the pointer as you pick) and ≈624 on step 6. Clicking through means chasing the button. Expected: the choice and answer rows keep their room, so the buttons never move.

7. **Medium. The praise says something the picture contradicts.** Step 5, right answer: "Sam can read the file, and nothing more. That is the right role." The card directly above shows Sam can also see the list of files, and the role covers every file in the bucket, not "the file". Expected: "Sam can see and read the files in this bucket, and change nothing."

8. **Medium. The bucket looks like a waste bin.** A tapered tub with a flat lid holding a document is the usual "delete" picture. On a screen about somebody not reaching a file, the first reading is "the invoice is in the bin". The caption rescues it only if read. The invoice Sam asks for is also never named. Expected: an open bucket or folder shape, and a file name such as "invoice.pdf".

9. **Small. The wrong role card looks approved.** Step 5, pick BigQuery Data Viewer or Storage Admin: the card has the same green border and green keys as the right one, and Admin also gets a green tick and green dot above a red "Not this one". Expected: a neutral card until the answer is right, and a warning tone (not success green) for "works, but too much".

10. **Small. The end has no way onward.** Step 6's one primary button is "Start again", which invites redoing what was just finished. Leaving is the small "All lessons" link at the top. Expected: "Done" as the primary action, "Start again" plain. The idea kept also drops the other thing step 5 taught: give the smallest role that works.

11. **Small. Keyboard help is invisible.** No lesson screen hints at Right, Left or Escape, which the brief asks for where shortcuts apply. Expected: quiet key hints beside "Back" and "Next".

12. **Small. Step 2's choices use words not yet taught or not true to the story.** "Sam has no permission" uses "permission" one step before it is explained, which also makes it the obvious pick; "Sam typed it wrong" refers to typing that never happened. Expected: "Sam isn't allowed", "Sam asked for the wrong file".

13. **Small. The list says nothing about what you are getting.** The lesson row shows only the title and "Not started". "IAM" is never spelled out, and "about 2 minutes" is not said. Expected: "Access (IAM): who can do what" and "6 steps, about 2 minutes".

## What works well

- One idea, one story, short sentences. Titles such as "Keys come in bunches" can be remembered.
- Every Google word is introduced after the plain one.
- The picture stays in place between steps, so what changes is easy to spot.
- Wrong answers explain why, and can be tried freely; "It works, but ... Too much." is the best moment of the lesson.
- The closing Who / Can do what / On which thing table is exactly right.
- Dark mode and 1000×700 fit with nothing cut off, and Learn is offered where a newcomer is: sign-in and welcome.
