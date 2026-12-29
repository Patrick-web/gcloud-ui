# Cards

The longer explanations of tabs and fields, built in step 8 of `docs/ui-improvements-plan.md`. The approved mock-up is `docs/prototypes/cards.html`.

## Where they show

- A "?" after a row of tabs, for the tab that is shown, and on the lines "Severity", "Principal email" and "Who".
- On a first visit the card's first sentence stands below the tabs until "Got it" is pressed. It is remembered in the settings.
- "What is this?" (the `?` key or Cmd+K): the next click on a tab opens its card and does not switch. Escape leaves.
- The Guide (Cmd+K): every card, searchable, each with "Show me".

The words are in `crates/core/src/explain.rs`, the drawing in `crates/app/src/ui/cards.rs`.
