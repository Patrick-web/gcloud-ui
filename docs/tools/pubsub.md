# Pub/Sub

## TL;DR

- This tool shows which subscriptions of a project are falling behind, who listens to each topic, and what is in the waiting messages.
- Looking at messages counts as a failed delivery for each one. The tool says so first and never removes a message.
- It can send one message, and send failed messages again to the topic they came from.
- Nothing can be created, edited or deleted, apart from the failed messages that were sent again.

The plan, with the facts that were checked, is `pubsub-plan.md`. Where this and `../DESIGN.md` differ, `DESIGN.md` wins.

## The jobs, ranked

1. **Is something falling behind?** One list of subscriptions, by waiting messages or by the age of the oldest.
2. **What is in the messages?** A few of them, with their attributes, as formatted JSON.
3. **What failed, and send it again** after the fault is fixed.
4. **Who listens to this topic?**
5. **Send a test message.**

## What the web console does today, and where it wastes time

- The list of subscriptions shows the backlog late and in a column that has to be found.
- Pulling messages has a tick box that acknowledges, which loses them.
- Nothing warns that looking can move a message to the dead-letter topic.
- Sending failed messages again is a script you write yourself.
- A topic does not say plainly that nobody listens and messages are lost.

## Two layouts, and the choice

- **A: two lists, then a page each.** Subscriptions can be sorted by backlog across all topics. Who listens takes one click.
- **B: one tree, subscriptions under their topic.** Shows who listens at a glance, but a backlog hides in a closed branch.

**A**, because job 1 comes first and needs one sorted list.

## Screens and how you move between them

The tool has two views, as tabs in the page header: **Subscriptions** (first) and **Topics**. The path bar says where you are: `Project / Pub/Sub / Subscriptions / name`.

- **Subscriptions:** name, topic, delivery (Pull, Push, BigQuery, Cloud Storage, Bigtable), waiting, oldest. Sorted by waiting, most first; unknown numbers stand last. Below: the count and when the numbers were read.
- **One subscription**, tabs **Overview** (the two numbers with their time, a graph of each, settings in words), **Messages** (peek, and replay where this receives dead letters) and **Access**.
- **Topics:** name, subscriptions, retention, schema. A topic with none is marked "No subscriptions".
- **One topic:** its subscriptions with their backlog, its settings, **Access**, and the primary action **Publish**.
- **Messages:** a table (published, ordering key, size, deliveries, start of the text) and the details panel: attributes, then the body as formatted JSON, plain text, or "Not text" with its size and "Save to file".

Lists open as tables, not columns: the numbers are the point.

## Keys

| Key | Does |
|---|---|
| ⌘9 | Opens Pub/Sub |
| ⌘F | Filter |
| Return | Open |
| ⌘Enter | Peek (⌘P switches the project everywhere) |
| ⌘R | Reads the numbers and lists again |
| Esc | Closes the panel, then goes back |
| ⌘K | Every topic and subscription |
| ⌘C | Copies the name, or the message in the panel through the secret check |

## Peek

Receives up to 10 messages and hands them straight back. It never acknowledges. The first time, and every time where the table says so, a question comes first with Cancel focused.

| The subscription has | What the question says | Asked |
|---|---|---|
| Nothing special | The real reader gets these messages again. | Once per session |
| A dead-letter rule | Each look counts as a delivery. After about N, a message moves to the dead-letter topic. | Every time |
| Message ordering | Later messages with the same ordering key are delivered again. | Every time |
| Exactly-once delivery | A late hand-back can be refused, and the message stays hidden until its deadline. | Once per session, and the result names what is still held |
| Push or export delivery | No question: Peek is off and says why. | |

Closing the page during a peek still hands the messages back. The result says "Showing 4 received", never "4 messages".

What a message holds is never saved: copying its ordering key, its text, its row or the whole message puts it on the clipboard only, never in Copies.

## Publish

Data, attributes and an optional ordering key. Needs editing switched on. A question names the topic and everyone who listens; in a production project the topic name is typed. What was typed stays after a failure. A lost answer is not sent again by itself: the page says it may or may not have been sent.

## Replay

1. On a subscription of a dead-letter topic: peek, tick messages (at most 100), "Send again".
2. The question names the original topic, all its subscriptions and the number of messages. In production the topic name is typed.
3. Each message is published, and acknowledged only after Google accepted it. It stops at the first failure and says how many were sent, how many remain.

A message can arrive twice if the last acknowledge fails. It is never lost. Messages that can't be pulled again are counted as not found and stay where they are.

## Every state

| State | What is shown |
|---|---|
| Loading | A spinner, with a button to stop |
| Refreshing | The old rows stay |
| No topics | What Pub/Sub is for, and the command that creates a topic |
| Topic with no subscriptions | A warning: messages sent to it are lost |
| Filtered to nothing | Says so, with "Clear filter" |
| Nothing waiting | "Nothing is waiting" |
| Peek returned nothing although messages wait | Says that this is normal, with "Peek again" |
| Push or export | Peek off, with the reason |
| Topic deleted under a subscription | "Topic deleted" |
| No permission to list, peek or publish | The permission's name and the role to ask for |
| API disabled, signed out, offline, quota | The shared states |
| Numbers not available | A dash and the reason below the list, never 0 |
| Message that is not text | Its size, and "Save to file" |
| Very large message | The start, how much is not shown, and "Save to file" |
| Hand-back failed | Which messages stay hidden, and for how many seconds |

## What can go wrong and what it costs

- **A peek moves a production message to dead letters.** The question says so with the limit.
- **Replay repeats side effects** in other subscribers of the original topic. The question lists them.
- **Reading numbers is billed** by Monitoring per series: about 2 series per subscription per read, first million a month free. Read only while a Pub/Sub page is open.
- **Personal data on screen.** Message contents are never saved in settings, history, the restored window or logs.

## Left out

| What | Why |
|---|---|
| Create, edit, delete topics and subscriptions | Owned by deploy tools |
| Acknowledge, purge, seek | Loses data |
| Following messages live | Keeps taking them from the real reader |
| Publishing many, load testing | Not what this is for |
| Schema editing | The name is shown |
| Peek through a temporary copy subscription | Creates something in your project, and sees only new messages |
