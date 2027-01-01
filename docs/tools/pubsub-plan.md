# Plan: Pub/Sub

## TL;DR

- This is the plan for a tool that shows a project's topics and subscriptions, how far behind each one is, and lets you look at waiting messages, send one, and resend failed ones.
- Looking at messages is not free of side effects in Pub/Sub: each look counts as a failed delivery. The tool says so before it looks, and never removes a message.
- Resending a failed message sends it to everyone who listens to that topic, not only to the one that failed. The tool shows who before you confirm.
- A few points are checked first.
- Nothing is built by this plan. Section 11 has five choices with a default each; change any you disagree with.

## 1. The jobs, ranked

1. **Is something falling behind?** One list of subscriptions, sorted by waiting messages or by the age of the oldest.
2. **What is in the messages?** Read a few, with their attributes, as formatted JSON.
3. **What failed, and resend it** after the fault is fixed.
4. **Who listens to this topic?**
5. **Send a test message.**

## 2. First version

| In | Out, and why |
|---|---|
| Topics and subscriptions, and how they connect | Creating, editing or deleting them: owned by deploy tools |
| Waiting messages and oldest age, with a graph | Removing messages (acknowledge, purge, seek): loses data |
| Settings: push or pull, retention, ordering, dead letters, filter | Seek to a time or snapshot: see choice 2 |
| Peek at messages | Following messages live: would keep taking them from the real reader |
| Publish one message | Publishing many, or load testing |
| Replay dead letters | Schema editing. The schema name is shown |

## 3. Layout

| | A: two lists, then a page for each | B: one tree, topics with their subscriptions under them |
|---|---|---|
| Looks like | Scheduler and Tasks | Spanner's explorer |
| Good | Subscriptions can be sorted by backlog across all topics | Shows who listens at a glance |
| Bad | The connection takes one click | A backlog is hidden inside a closed branch, and job 1 needs a sort |

**Chosen: A.** Two tabs, **Subscriptions** (first) and **Topics**. A subscription page has **Overview**, **Messages** and **Access**. A topic page lists its subscriptions and has **Publish**.

Shortcuts: `⌘F` filter, `Return` open, `⌘P` peek, `⌘R` refresh the numbers, `Esc` back. `⌘K` finds every topic and subscription.

States to design: loading, refreshing, no topics, a topic with no subscriptions (messages sent to it are lost), filtered to nothing, nothing waiting, peek returned nothing although messages wait, a push or export subscription (no peek), no permission to list, to peek or to publish, API disabled, signed out, offline, quota reached, numbers not available, a message that is not text, a very large message.

## 4. Peek, and what it costs

Google offers no way to read a message without receiving it. Peek therefore receives up to 10 messages and hands them straight back (deadline set to 0). It never acknowledges.

Handing back counts as a failed delivery. So:

| The subscription has | Effect of a peek | The tool |
|---|---|---|
| Nothing special | The real reader gets the message again | Says so once per session |
| A dead-letter rule | A few peeks can move a message to the dead-letter topic (after 5 to 100 tries) | Asks every time, with the limit |
| Message ordering | Later messages of the same key are delivered again | Asks every time |
| Exactly-once delivery | A late hand-back can be refused | Says which messages are still held |
| Push or export delivery | Not possible to pull | Peek is off, with the reason |

If handing back fails, the tool says that the messages stay hidden from the reader until their deadline, and for how long.

Peek returning fewer messages than are waiting is normal. The screen says "Showing 4 received", never "4 messages".

## 5. Replaying dead letters

1. Pick messages on a subscription of the dead-letter topic.
2. The question names the original topic, **all** its subscriptions, and the number of messages. In production the topic name is typed.
3. For each message: publish it to the original topic, wait for Google to accept it, only then acknowledge the dead letter.
4. Stop at the first failure and say how many were sent, how many remain.

A message can arrive twice if the last acknowledge fails. It is never lost by this order. The attributes Google added for dead letters are removed before publishing. At most 100 messages per action.

## 6. Rules

- Publish and replay need editing switched on. Peek works when editing is off, after the warnings above.
- Message contents are never saved in settings, history, the restored window or logs.
- Copying goes through the normal secret check.
- Stopping or closing during a peek still hands the messages back.

## 7. Step 0: facts to confirm

Read in Google's documents on 31 December 2026:

- A pull holds at most 1,000 messages or 10 MB, and may return fewer than asked.
- A deadline of 0 counts as a failed delivery.
- One publish holds at most 10 MB; a message at most 100 attributes.
- Seeing and receiving are different roles: Viewer can list, Subscriber can pull.
- Backlog comes from Cloud Monitoring: `num_unacked_messages_by_region` and `oldest_unacked_message_age_by_region`.
- 6,000 admin requests per minute per project.

Confirmed from Google's documentation on 2 January 2027 (not tried against real Google):

| Question | Answer | What the tool does |
|---|---|---|
| Names of the dead-letter attributes | `CloudPubSubDeadLetterSourceDeliveryCount`, `...SourceSubscription`, `...SourceSubscriptionProject`, `...SourceTopicPublishTime`, and `...SourceDeliveryErrorMessage` (export subscriptions only). **None names the original topic** | The original topic is the topic of the source subscription. If that subscription is gone, the one topic whose subscriptions name this dead-letter topic; if there are several, the message can't be replayed. All `CloudPubSubDeadLetter...` attributes are removed before publishing |
| How late are the backlog numbers? | Sampled every 60 seconds, visible up to 120 seconds later; gaps of several minutes happen | Each number has its time. No point means unknown, never 0 |
| Is reading graph data billed? | Yes: $0.50 per million time series returned, the first million a month free per billing account (since 2 October 2025). Google's own metrics cost nothing to collect | Read when a Pub/Sub page is open and on refresh, never in the background |
| Backlog of all subscriptions in one request? | Yes: `timeSeries.list` takes one metric type, and without a subscription in the filter returns a series for each | Two requests (count and age), grouped by subscription, regions summed (count) or the highest (age) |
| Is the delivery limit of a dead-letter rule exact? | No: 5 to 100, forwarded on a best-effort basis, and the count can reset | Says "about" |
| Exactly-once delivery and a late hand-back | `INVALID_ARGUMENT` for an expired id; the shape of per-message details is not documented | If handing back everything is refused, each message is handed back alone to learn which are still held |
| Limits of a message | Data 10 MB, 100 attributes, key 256 bytes, value 1,024 bytes; one publish request 10 MB | Checked before sending |

## 8. Steps

1. Part A: the `MetricsApi` and line graph planned for Cloud Run. Whichever tool is built first makes them.
2. `crates/core/src/pubsub/`: names, settings in words, what a peek will do, the replay order. Plain tests.
3. `crates/gcp/src/pubsub.rs`: a `PubSubApi` trait. It has no acknowledge method outside replay.
4. `crates/fakecloud/src/pubsub.rs` (section 9), which keeps delivery counts and dead-letter moves like the real service.
5. `crates/app/src/tools/pubsub/`: lists with backlog.
6. Topic and subscription pages, Access.
7. Peek.
8. Publish.
9. Replay.
10. Photos, `⌘K`, mutants, then one independent review.

Tests are in `crates/app/tests/pubsub.rs`. Each step follows the loop in `AGENTS.md`.

| Ids | What they prove |
|---|---|
| P001–P012 | Lists: all pages, sort by backlog and age, filter, unknown numbers never shown as 0, `⌘K` |
| P020–P028 | Pages: settings in words, subscriptions of a topic, warning for a topic with none |
| P030–P044 | Peek: the warnings, never acknowledges, always hands back, also when stopped, JSON, binary, push refused |
| P050–P056 | Publish: editing on, attributes, ordering key, size limits, text kept after a failure |
| P060–P070 | Replay: who is reached, typed name, publish before acknowledge, partial failure counted |

Ids go into `docs/tools.json` only when the build starts.

## 9. The stand-in cloud

Invented data only: 60 topics and 140 subscriptions, one 2 million behind, one stuck for days, push and export subscriptions, ordering, a dead-letter pair with failed messages, a topic with no subscriptions, binary and large messages, unicode, an empty project, one without permission. Faults: slow, 403, 429, a publish that fails half way, a hand-back that fails.

## 10. Risks

1. **A peek moves a production message to dead letters.** Section 4; the stand-in proves the warning appears.
2. **Replay causes a second round of side effects** in other subscribers. The question lists them.
3. **Personal data on screen or in photos.** Invented data in tests; nothing saved.
4. **Real Google cannot be tried here.** Checks for the user go in `docs/VERIFY_WITH_REAL_GCP.md`, on a throwaway topic only.

## 11. Choices for the user

| # | Choice | Default |
|---|---|---|
| 1 | Peek while editing is off | Yes, with the warnings |
| 2 | Seek (rewind a subscription) | Not in the first version |
| 3 | Publish and replay in the first version | Yes |
| 4 | Peek through a temporary copy subscription, which disturbs nobody but only sees new messages and creates something in your project | No |
| 5 | When to build it | After Cloud Run and Secret Manager: the order in the brief |
