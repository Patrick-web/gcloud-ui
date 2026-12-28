# Logs explorer landscape: jobs, complaints, capabilities, ideas

Research date: 2026-12-28. Web sources only. User quotes are word for word (spelling as written), pulled from the Hacker News API, the Stack Exchange API, Google's developer forum JSON and a public Reddit archive (pullpush.io; the Reddit links are the original permalinks, which could not be opened directly from this machine, so each Reddit quote is "archive copy, permalink not opened"). Anything not confirmed in a primary source is marked UNCONFIRMED.

## TL;DR

- People mostly open a log tool to troubleshoot: narrow to one service and a time, look for errors, search for a word or an id, then read what happened just before and after. Our tool should make those four moves need no query language at all.
- Google's Logs Explorer is liked for needing no setup, for having every service's logs in one place, for its simple filter text and its links that carry the query. It is disliked for being slow and heavy, for hiding the message behind fields you must expand, for making "what happened around this line" awkward, for a 10,000-entry download limit, and for a time control that confuses.
- The strongest ideas elsewhere: click a value to include or exclude it, a count chart you can drag to zoom, "show surrounding lines", live tail that pauses when you scroll, a side panel for one entry, patterns that fold repeated lines, and a search box that is both a builder and plain text.
- For people moving from Google's tool: accept the same query text, use the same words (severity, resource, log name, summary fields, "Jump to now", "Show matching entries / Hide matching entries"), and keep its links pasteable.
- Nothing for you to do. Weak spots are marked UNCONFIRMED; the ranking of jobs 3 to 5 rests partly on judgement because no vendor publishes usage numbers.

## 1. Jobs: what people do in a log explorer

### 1.0 What the evidence is, and how strong

| # | Source | What it says | Strength |
|---|---|---|---|
| E1 | Microsoft survey of 105 engineers + 12 interviews, "An Empirical Study of Log Analysis at Microsoft", ESEC/FSE 2022, https://www.microsoft.com/en-us/research/publication/an-empirical-study-of-log-analysis-at-microsoft/ (PDF read from the web archive copy of the author's page) | How they analyse logs: "a large number of engineers (43%) search keywords to find related logs. Many participants (40%) use statistical analysis (e.g., filter, count, sum, trend) to understand logs" and "a small portion of (15%) participants read logs line by line". Pain: "Correlating logs from various sources is challenging"; "hard to correlate logs to understand the issue"; noise: "non-fatal errors that will pop up can significantly increase the analysis time". 42% often or always work on logs they did not write. | Strong (numbers, one company) |
| E2 | Microsoft, "The Bones of the System: A Case Study of Logging and Telemetry at Microsoft", ICSE 2016, https://www.microsoft.com/en-us/research/wp-content/uploads/2016/02/ICSE-logging-submisson.pdf | "66% do troubleshooting once or more per week; 63%, monitoring". Troubleshooters do four things: "(1) Filtering data", "(2) Searching data" ("CTRL+F, look for the word unexpected"), "(3) Identifying patterns", "(4) Correlating data". | Strong |
| E3 | He et al., "A Survey on Automated Log Analysis for Reliability Engineering", ACM CSUR 2021, https://arxiv.org/pdf/2009.07237 | "Traditionally, engineers perform simple keyword search (such as "error", "exception", and "failed") to mine suspicious logs" | Medium (literature review) |
| E4 | Google SRE book, ch. 12 "Effective Troubleshooting", https://sre.google/sre-book/effective-troubleshooting/ | "Text logs are very helpful for reactive debugging in real time"; "You may need to analyze system logs across one or many processes."; "Tracing requests through the whole stack using tools such as Dapper provides a very powerful way"; "Recent changes to a system can be a productive place to start identifying what's going wrong." (Quotes relayed by a summarising fetch: wording UNCONFIRMED to the letter.) | Medium (practice, no numbers) |
| E5 | Google Cloud blog, 14 Apr 2020, https://cloud.google.com/blog/products/management-tools/troubleshoot-issues-faster-with-cloud-logging | Users' needs named as "troubleshooting issues, verifying deployments, and ensuring compliance"; "We know you spend most of your monitoring time analyzing those results". (Relayed by a summarising fetch.) | Medium (vendor, no numbers) |
| E6 | Google Cloud blog, 26 Apr 2022, https://cloud.google.com/blog/products/devops-sre/querying-logs-just-got-easier-in-cloud-logging | "Over the past 2 years, we heard feedback that many users needed simple free text search to find their logs."; "We also heard that users wanted to build a query using the dropdown selectors."; "We've heard feedback that sometimes all that's needed is the raw text of logs." (Relayed by a summarising fetch.) | Medium: this is Google saying what its own users asked for |
| E7 | Grafana blog, 9 Apr 2024, https://grafana.com/blog/2024/04/09/find-your-logs-data-with-explore-logs-no-logql-required/ | "If you aren't digging into your logs every day, you might not have had a reason to learn LogQL."; "the last thing you want to do is wrestle with yet another query language." | Medium (vendor reasoning, no numbers) |
| E8 | HN, 2024, https://news.ycombinator.com/item?id=39980557 | "Pick an app label, pick a time period, look at raw logs. … sometimes I'll search for a specific term (error message etc) … then look at the logs around that. There's really no point writing complicated queries unless you need to." | One user, but describes the whole loop |
| E9 | HN, 2024, https://news.ycombinator.com/item?id=39980256 | "Often times even just negative filtering is quite useful. … Looking for logs specific to a customer support ticket. Filtering for logs by a traceId for distributed traces." | One user |
| E10 | HN, 2024, https://news.ycombinator.com/item?id=39980067 | "all I have ever wanted to do, when looking at logs, is see the log from one process, from beginning to end, as a text file." | One user, many agreeing replies |
| E11 | HN, 2024, https://news.ycombinator.com/item?id=39981291 | "when you have a specific symptom that happens on a particular instance, what you want to do is see logs in the order they happened, and Kibana isn't close." | One user |
| E12 | HN, 2018, https://news.ycombinator.com/item?id=17516497 | "An example use-case here is "select all logs with this request correlator", which could include thousands of logs from a request, then jump around that log stream to look for interesting events." | One user |
| E13 | Stack Overflow view counts (a rough measure of how many people hit a need): "does not contain" filter 63k views https://stackoverflow.com/questions/47670610 ; GROUP BY in Logs Explorer 15.6k https://stackoverflow.com/questions/71808412 ; non-empty string filter 11.5k https://stackoverflow.com/questions/65747746 ; key existence 9.6k https://stackoverflow.com/questions/74608203 | Excluding noise and counting things are needs people cannot work out alone. | Medium |
| E14 | Reddit r/devops, 2025 (archive copy), https://www.reddit.com/r/devops/comments/1i0lumb/expensive_logging/m76us8s/ | "When troubleshooting, I would just grep logs for keywords (like an error sentence) and look for occurrences and patterns." | One user |

No vendor (Datadog, Grafana, Honeycomb, Axiom, Vercel, Sentry) publishes numbers on which actions their users take most: searched, not found. UNCONFIRMED that such data exists in public.

### 1.1 The ranked five

| Rank | Job | Evidence | How sure |
|---|---|---|---|
| 1 | **See what went wrong for one service around a time.** Narrow to a resource, a time window and a severity, then read. | E2 (troubleshooting is the weekly activity, filtering is step 1), E5, E6 (Google put resource, log name and severity menus first because users asked), E8 ("Pick an app label, pick a time period, look at raw logs"), E4 ("what touched it last"). | High that it is first: every source starts here. |
| 2 | **Search for a word, a message or an id.** An error text, a user id, an order number, a ticket's reference. | E1 (43% keyword search, the largest single method), E2, E3, E6 ("many users needed simple free text search"), E9, E14. | High. The order of 1 and 2 is close; in practice they are one move (scope, then search). |
| 3 | **Read around a hit: what happened just before and after, in order, for that one process.** | E8 ("then look at the logs around that"), E10, E11, and the complaints in 2.4 below (Stack Overflow: "I often need to look at previous or subsequent entries"). | Medium-high that the job is common; its rank is judgement. It is the job the incumbent serves worst, so the gain is largest. |
| 4 | **Open one entry fully, and pivot from a value in it** (include, exclude, follow its trace or request id across services). | E1 (correlating across sources is a top pain), E2 (correlating is step 4), E9 (trace id; "negative filtering is quite useful"), E12, E13 (the 63k-view "does not contain" question), E4. | Medium. Two jobs are merged here on purpose: the pivot always starts from an open entry. |
| 5 | **Watch live while reproducing or deploying, then hand it over** (link, copy, download). | E5 ("verifying deployments"), E4 ("reactive debugging in real time"), HN 2018 "There's no way to tail logs … It feels like such a missed opportunity" https://news.ycombinator.com/item?id=17527044 ; the existence of stern, k9s logs, Datadog and Better Stack Live Tail as whole products; sharing: a Reddit helper answers with a ready query link https://www.reddit.com/r/googlecloud/comments/ujop7x/cannot_delete_vm_instances_permanently/i7k8xwp/ | Low-medium. No numbers. Live tail is used in bursts by fewer people; hand-over ends many sessions but is quick. Placing them together at 5 is judgement. |

Also real, but outside the first five: **counting and grouping** ("which IP called most") — E1's 40% "statistical analysis" and E13's GROUP BY question show demand, but Google's own answer is a different product (Log Analytics, SQL), and for a reader of logs the cheap version is facet counts and a histogram. **Folding repeated lines** (E2's "identifying patterns"; https://stackoverflow.com/questions/72046615).

What is judgement, plainly: the order of 3, 4 and 5; and treating "search" as separate from "scope". What is solid: troubleshooting dominates, keyword search and filtering are the first two moves, correlation is the hardest.

## 2. Google Cloud Logs Explorer: complaints and praise

Dates matter: the product was rebuilt in 2020 (E5), so complaints before then describe the old "Logs Viewer" and are marked (old). They are kept where the same complaint returns later.

### 2.1 Slow and heavy

1. "UI is super-slow, yet it drops old records when you scroll, so scrolling up and down by more than 100 lines causes a reload of the logs I was just looking at." (old, 2018) https://news.ycombinator.com/item?id=17516497
2. "my machine is pegged at 100% cpu, slogging through logs viewer like molasses." (old, 2019) https://news.ycombinator.com/item?id=21461565
3. "the company that shipped Google search also shipped a log searching and filtering interface that's slower than our self-hosted kibana while searching over multiple orders of magnitude less data." (2022) https://news.ycombinator.com/item?id=32548460
4. "while filtering logs, it can take a few seconds for my keystrokes to show up." (2024, Firefox) https://news.ycombinator.com/item?id=40736489
5. "I spend a lot of time in the GCP log explorer and the UI is very "jumpy" in Firefox." (2023) https://news.ycombinator.com/item?id=36760598
6. "The GCP tools are a performance disaster in both Chrome and Safari in my experience. It can be actively painful at times on some screen like the log viewer." (2025) https://news.ycombinator.com/item?id=45039972
7. "It's slow af, can't properly log json or multi like outputs (stack traces much?) and the interfaces for adjusting time is fucking dogshit. And just for shits, the default display order is reversed between eg the cloud run logs preview and the logs explorer view." (2023, r/Firebase, archive copy) https://www.reddit.com/r/Firebase/comments/1131gwt/has_anyone_else_experienced_this_node_js_servers/j8noq6x/
8. "Re-running the search is painfully slow for exploring results like this." (old, 2018) https://news.ycombinator.com/item?id=17516497
9. Google's own troubleshooting page admits the timeout: "The query scope was set too large and couldn't complete within a reasonable amount of time." with the error "deadline expired before operation could complete" https://docs.cloud.google.com/logging/docs/view/troubleshoot

### 2.2 The query language is hard to guess

10. "I got hard time while trying to figure out searching and filtering Stackdriver logs." (old, 2018) https://news.ycombinator.com/item?id=17515454
11. "But I'm not able to find a way to add a NOT operator." (2017, 63k views: the most viewed question found) https://stackoverflow.com/questions/47670610/how-make-a-filter-does-not-contain-in-google-stackdriver-logs
12. "Personally I find stackdriver and logs explorer to be extremely confusing" (2022, archive copy) https://www.reddit.com/r/googlecloud/comments/t67rdk/how_to_get_logs_for_when_a_gke_cluster_scales_up/hzc49vk/ and the asker in the same thread: "I know this should be possible with Logs Explorer, but that really really confuses me" https://www.reddit.com/r/googlecloud/comments/t67rdk/how_to_get_logs_for_when_a_gke_cluster_scales_up/hzb634f/
13. "This did not return any result. There are thousands of entries" (a `!= ''` test on a nested field; 2021, 11.5k views) https://stackoverflow.com/questions/65747746/query-logs-for-filter-non-empty-strings-in-google-cloud-logs-explorer
14. "is it possible to query for the existence of a particular key in the jsonPayload dict?" (2022, 9.6k views) https://stackoverflow.com/questions/74608203
15. "It works, but it searches in all my logs. But I want to search in the f…" (free text and an existing filter did not combine as expected; 2021) https://stackoverflow.com/questions/66486151/search-for-a-value-in-all-fields-while-having-an-existing-filter-in-cloud-loggin
16. A user built their own tool: "a lightweight, free way to query logs without using the nasty gcloud ui or paying out of your ass for datadog"; repository description: "didnt like the default gcloud log explorer and didnt want to use their query language." https://github.com/jamoowen/log-leopard
17. "But I have no idea how to do this with Logs Explorer." (count requests per IP; 2022, 15.6k views) https://stackoverflow.com/questions/71808412/something-like-group-by-with-logs-explorer
18. "I can't find any method for adding comments in the docs." (2018; comments in queries) https://stackoverflow.com/questions/53752847/google-stackdriver-logging-add-comments-to-advanced-filter

### 2.3 The message is hidden; expanding is clumsy

19. "when I click on either of the lines I just get a lot of information but the only thing I care about, the error message, is not there." (2022) https://stackoverflow.com/questions/71386202/how-do-i-see-the-full-error-message-in-gcp-logs-explorer
20. "all log summaries show up POST 0 B null ms curl/7.68.0 … which is not really informative and I need to expand each log to see what it is." (2023) https://stackoverflow.com/questions/74988202/cloud-run-service-logs-summary-is-not-textpayload
21. "Now, to view the messages, it is necessary to open the log and expand the protopayload > line fields to see the different lines of the messages within the JSON." (2024) https://discuss.google.dev/t/the-log-view-in-the-log-explorer-does-not-display-the-logmessage/143676
22. "Go to Logs Explorer where I see bunch of logs which tells me nothing." (2024, a learner) https://discuss.google.dev/t/make-my-logs-explorer-more-human/141682
23. "I have to add resource.labels.service_name to the Custom Summary Fields whenever I open a new Log Explorer window" and "I can't modify default summary fields to apply on any new log explorer window" (2024) https://discuss.google.dev/t/log-explorer-default-summary-fields-function-name-for-gen2-cloud-functions/164207
24. "How can I add them for my own labels i.e. a user or request id." (field chips only for built-in HTTP fields; 2023) https://stackoverflow.com/questions/77494408/how-to-add-field-buttons-to-log-explorer-in-gcp
25. "Now I would like to extract or at least highlight specific parts, e.g. error code or response time. … Is this possible directly in the Logs Explorer?" (2023) https://stackoverflow.com/questions/76330142
26. Truncated values: "how am I supposed to debug and verify for myself if I can't see what's going on in the logs?" (2026, archive copy; thread title "When did google cloud logs start truncating") https://www.reddit.com/r/googlecloud/comments/1scita3/when_did_google_cloud_logs_start_truncating/p2wstvq/ ; earlier: "Stackdriver logs seems to truncate log lines exceeding ~256 chars. This is really annoying" (old, 2017) https://stackoverflow.com/questions/42679364/can-we-disable-gcp-stackdrivers-truncation-of-log-lines

### 2.4 Cannot see the context around a line

27. "this is very awkward as I often need to look at previous or subsequent entries. I often have to re-enter a new search specifying a time window or just jumping to the time in question. And if I want to look for other examples I then have to go through the whole process again which I find very frustrating." (old, 2019) https://stackoverflow.com/questions/57141948/jump-to-search-text-in-stackdriver-logs-viewer
28. "Stackdriver also doesn't let you filter for log lines matching a particular string, and then find its neighboring log lines." (old, 2017) https://stackoverflow.com/questions/42679364
29. "I'd love a quick way to "show raw logs for this time-period/search" so that I can either copy into a text editor or use browser search to explore." (old, 2018) https://news.ycombinator.com/item?id=17516497
30. "Compared to working with Linux journals using the tried and true text manipulation tools, it feels like looking through a straw with oven mitts on." (2024) https://news.ycombinator.com/item?id=39980389
31. "What i would like to know is, is there a way to see the logs of all the above 3 resource together in a sequence they were triggered." (2021, archive copy) https://www.reddit.com/r/googlecloud/comments/q3em03/how_to_see_the_logs_of_all_functions_executed_by/hft9sqm/

### 2.5 Download and export limits

32. "I'd happily download a 500 MB text file instead, but there is an arbitrary limit to how much I can grab (10k lines IIRC)." (2024) https://news.ycombinator.com/item?id=39980389
33. "Logs Explorer only lets you download 10,000 entries and I have millions." (2022) https://discuss.google.dev/t/logs-explorer-to-big-query/89958
34. "it is not exporting all the logs and only exporting 1392 logs. So not able to understand as to why this is the case." (2022) https://stackoverflow.com/questions/72985622/are-there-any-limits-when-exporting-logs-from-cloud-logging
35. "After keeping the command running continuously for 3 days (!), I still only had 20% of the log data." (old, 2018, the command line, not the page) https://news.ycombinator.com/item?id=17527044
36. Google's own page: "The download feature isn't intended for the bulk download of logs." https://docs.cloud.google.com/logging/docs/view/troubleshoot

### 2.6 Time control and time format

37. "Meanwhile the minor stupid things like displaying dates in MM/DD/YYYY format in date pickers, using AM/PM for time? Oh, they stay on." (2020) https://news.ycombinator.com/item?id=25360545
38. The opposite wish, which shows it must be a setting: "I'm wondering if it's possible to see 12-hr time format in the log timestamps? … I couldn't find any setting to change the time format." (2024) https://stackoverflow.com/questions/78681894/change-time-format-in-gcp-logs-explorer
39. Google documents the trap as a known problem, "Query results time range doesn't match query": "Adjusting these time controls doesn't alter the query expression in the Query pane." A timestamp written in the query silently wins over the time picker. https://docs.cloud.google.com/logging/docs/view/troubleshoot
40. "the interfaces for adjusting time is fucking dogshit" (2023, as in 7).

### 2.7 "Nothing found" while there is something

41. "The Log ingestion tab shows that the data is actually ingested and I am able to retrieve the entries using gcloud logging read or using the API explorer." but "the logs are not visible in the Log Viewer" (2020, 9k views) https://stackoverflow.com/questions/62003277/logs-not-showing-in-google-cloud-logging-ui
42. "something is not quite right with the Log Explorer search." (2022, archive copy) https://www.reddit.com/r/googlecloud/comments/uodnry/gcp_lost_logs/i8h46e8/
43. "if I do a clearly unique thing, like a client IP address from access logs logged to stdout, zero hits." (2022, archive copy) https://www.reddit.com/r/googlecloud/comments/yxjgto/persisting_logs_for_workloads_in_gke/ixj3w2i/
44. "when I go for more detais on Logs Explorer I see a No data found message." (2023, archive copy; arriving from another product's "view logs" link) https://www.reddit.com/r/googlecloud/comments/18nwpte/finetuning_generative_ai/keenu8b/
45. Google's page lists the silent causes under "My query is correct but I still don't see log entries": retention, scope, time range, future timestamps. https://docs.cloud.google.com/logging/docs/view/troubleshoot

### 2.8 Live tail

46. "There's no way to tail logs. The gcloud command doesn't have it, and the Console doesn't either. It feels like such a missed opportunity." (old, 2018; both exist now) https://news.ycombinator.com/item?id=17527044
47. "they have been redesigning the logs interface with fancy animations. And for the longest time ever they removed features from it like streaming logs." (2020) https://news.ycombinator.com/item?id=25360545
48. "When i check the logs explorer its often just doing nothing for like 5 minutes" (2025, archive copy; may be about late arrival after a deploy, not the page) https://www.reddit.com/r/googlecloud/comments/1oq4lqv/wtf_is_wrong_with_the_gcp_belgium_server/nngrfaa/
- No recent first-hand complaint that streaming itself breaks was found. "Streaming is flaky" is UNCONFIRMED.

### 2.9 Too many steps, crowded layout

49. "I would have to select individual resources to see their logs like for example to see my 3 resources in the Log Explorer in the New UI, i would go and click "Resource" select the resource, then select the location then the cf/workflow names." (2021, archive copy) https://www.reddit.com/r/googlecloud/comments/q3em03/how_to_see_the_logs_of_all_functions_executed_by/hft9sqm/
50. A Google employee answering a complaint about the mobile app's logs taking ten taps: "Re: 10 taps, acknowledge, yes we need to get better here" (2025, archive copy) https://www.reddit.com/r/googlecloud/comments/1l386ts/google_cloud_mobile_app_got_a_great_idea_for_a/my9usxl/
51. "I don't love the UI for querying logs, but it does the job and once you've got a few common queries bookmarked, it's not too bad." (2024, archive copy) https://www.reddit.com/r/devops/comments/1d8zyzu/how_does_the_logging_platform_of_your_company/l7cekcr/
56. A thread title: "The Logs Explorer has the least intuitive UI I've ever seen and I hate it", with the body "Bring back the old Function Logs tab!" (2024, r/Firebase, archive copy) https://www.reddit.com/r/Firebase/comments/193f9re/the_logs_explorer_has_the_least_intuitive_ui_ive/
57. "Google Cloud's logging system is powerful, but finding the right logs to query has been frustrating" (2025, archive copy) https://www.reddit.com/r/googlecloud/comments/1j85urp/struggling_to_find_a_simple_way_to_query_gcp/
52. Review sites (G2, TrustRadius) are reported by a search summary to say "hard to navigate when searching for relevant logs" and "cluttered interface": pages not opened, UNCONFIRMED.

### 2.10 Other

53. Repeated lines cannot be folded: "The message of this error is identical except for an event ID at the end." (2022) https://stackoverflow.com/questions/72046615/how-to-deduplicate-gcp-logs-from-logs-explorer
54. Severity shown wrongly for plain-text output: "the log explorer shows WARN and ERROR messages with severity INFO" (2022, 5k views; a cause on the sending side, but the reader meets it in the viewer) https://stackoverflow.com/questions/71158475/gcp-log-explorer-shows-wrong-severity-level-of-log-records
55. Request grouping is hard to get: "the entries are not grouping by request." (2021) https://stackoverflow.com/questions/68532576/how-to-bundle-cloud-logging-entries-by-request

Not found in user voices, so UNCONFIRMED as complaints: sharing links being unreliable (the evidence found is praise: people paste query links as answers), and JSON copy problems.

### 2.11 Praise: what must not be lost

- P1. Nothing to set up: "Man, logs explorer is like the best part of GCP, and you don't have to do fuck all to make it work." … "it would take a good amount of work just to re-create what you can do in logs explorer out of the box" (2024, archive copy) https://www.reddit.com/r/devops/comments/1boxx67/senior_devops_doesnt_know_anything_its_really/kww29vv/
- P2. All sources in one place and a simple language: "personally I quite like it, especially for looking through logs from multiple sources at the same time. Being able to put all your logs through there, and then search them with a simple query language, feels very convenient." (2024) https://news.ycombinator.com/item?id=39982185
- P3. "Logs Explorer on GCP is pretty good" (2025) https://news.ycombinator.com/item?id=45105763
- P4. "Even the log explorer is better than cloudwatch." (2024, archive copy) https://www.reddit.com/r/googlecloud/comments/1ehcehp/whats_the_advantage_of_gcp/lfyoo4z/
- P5. "Especially their Log Explorer is great." (2024, archive copy) https://www.reddit.com/r/devops/comments/1effwzg/aws_vs_gcp_vs_azure/lfn1h33/
- P6. Saved queries rescue it: "once you've got a few common queries bookmarked, it's not too bad." (2024, as 51) and Google staff: "create a saved search query in logs explorer on the web console and then use it in the logs explorer on mobile" (as 50).
- P7. The histogram: "The new histogram feature allows us to identify and drill down into issues quickly" (trivago SRE quoted by Google, 2020; vendor-chosen quote) https://cloud.google.com/blog/products/management-tools/troubleshoot-issues-faster-with-cloud-logging
- P8. Filtering and request grouping: "You lose out on all of the nice filtering and request grouping provided by the GCP log viewer." (2016, said by someone who could not get it) https://news.ycombinator.com/item?id=11338211
- P9. Automatic capture: "it does have the perk of providing zero-configuration log capture in GKE" (2018) https://news.ycombinator.com/item?id=17516497 ; "Stackdriver Logging with the google fluentd agent is actually pretty good and relatively cheap. … Logging feels more like part of GCP." (2020) https://news.ycombinator.com/item?id=21951210
- P10. The query lives in the link, so people answer questions with a link: "here is a link with a [pre-build query](https://console.cloud.google.com/logs/query;query=resource.type%3D%22gce_instance%22…)" (2022, archive copy) https://www.reddit.com/r/googlecloud/comments/ujop7x/cannot_delete_vm_instances_permanently/i7k8xwp/
- P11. "If you're happy with GCP Logs Explorer, it's a great tool." (2024, archive copy) https://www.reddit.com/r/googlecloud/comments/1fe19rq/we_are_the_cloud_experts_at_activelobby_with_17/lmkgd87/
- P12. "has incredible logging/metrics/alerting available from the GCP side" (2022, Cloud Functions) https://news.ycombinator.com/item?id=33219460

What to keep, in one line each: no setup and every resource already there (P1, P9); one place for all sources (P2); the short `field="value"` filter text (P2); saved and shareable queries carried in a link (P6, P10); the histogram (P7); request grouping (P8).

## 3. Capabilities of other log explorers, from their own documents

How to read this: 3.A covers the hosted tools, one line per tool under each of the 22 capabilities; 3.B covers terminal and desktop tools, one line per capability under each tool. Labels in "quotes" are the vendor's wording. "not documented" or "ABSENT" = the vendor's pages were read and say nothing; "UNCONFIRMED" = probably exists but no page read states it. Pages that could not be opened: Better Stack's Live tail page (404), Datadog's keyboard shortcuts page (404), one Elastic page (404). Google's own Logs Explorer is included as the first line of each, because it is the baseline people come from.

### 3.0 What stands out

1. Every hosted tool has click-to-filter from a value, a count chart and a whole-entry panel; these are table stakes, and the labels differ little.
2. Surrounding context exists in Datadog, Grafana, Kibana and Axiom as one menu item; Google has only the pin route. This is the clearest gap to close.
3. Download limits are low everywhere (1,000 to 100,000 rows). A desktop app can beat all of them.
4. Keyboard support for moving through entries is almost absent in hosted tools (Honeycomb `j`/`k` is the exception) and complete in terminal tools. A native app can have both.
5. Google states exact counts per field value beside the list and Datadog lists top values with counts; Grafana Explore counts over the displayed lines only and Kibana over a sample of records.
6. Stack traces are handled poorly everywhere: the best on offer is "escape newlines" (Grafana) and hl's four-way expand setting.

### 3.A Hosted tools, by capability

#### 3.A.1 Free text search

- **Google Cloud Logs Explorer**: "Search all fields" box. `hello world` becomes `SEARCH("hello world")` (token match, case-insensitive); backticks = exact phrase; double quotes = substring (slower). `AND` / `OR` / `NOT` must be capitals, `-` = NOT, no parentheses in that field. Run with "Run query" or Enter. — https://docs.cloud.google.com/logging/docs/view/building-queries
- **Datadog**: a bare term `hello` searches only `message`, `@title`, `@error.message`, `@error.stack`; `*:hello` searches all attributes (not valid in Live Tail); `"hello world"` is a phrase. — https://docs.datadoghq.com/logs/explorer/search_syntax/
- **Grafana Explore + Loki**: no bare free text; a line filter after a stream selector: `{app="mysql"} |= "error" != "timeout"`; `|~` / `!~` regex (unanchored, case-sensitive, `(?i)` for insensitive). Plus a client-side "Search logs" box over the loaded lines. — https://grafana.com/docs/loki/latest/query/log_queries/ and https://grafana.com/docs/grafana/latest/explore/logs-integration/
- **Grafana Logs Drilldown**: a line filter field (contains / excludes text), no LogQL ("Do all of this without writing LogQL queries."); plus client-side string search in the log list. — https://grafana.com/docs/grafana-cloud/visualizations/simplified-exploration/logs/view-logs/
- **Axiom**: Stream search bar with "Case sensitive" toggle and "Save search". In APL: `search "image"`, `search kind=case_sensitive "css"`, wildcards `"*x*"`, `field:"term"`, `and` / `or` / `not`. — https://axiom.co/docs/query-data/stream and https://axiom.co/docs/apl/tabular-operators/search-operator
- **Honeycomb**: no global free-text search; `contains` on a named field in WHERE. "Search within events" (beta) highlights matches in the loaded results and shows a count. — https://docs.honeycomb.io/investigate/query/build and https://docs.honeycomb.io/investigate/analyze/explore-events
- **Vercel runtime logs**: free text matches only `message` and `requestPath`. — https://vercel.com/docs/logs/runtime
- **Better Stack**: a "simple query" is case-insensitive full text across columns; `fulltext:"…"` forces it; regex `/Started (GET|POST)/` with trailing `i` for case-insensitive; no `*` / `?` wildcards. — https://betterstack.com/docs/logs/using-logtail/live-tail-query-language/
- **Kibana Discover**: "Enter a text string in the search bar to search all fields" (KQL); result depends on the index setting `index.query.default_field`. "Find in table" searches the loaded rows, Enter = next match, Shift+Enter = previous. — https://www.elastic.co/docs/explore-analyze/discover/search-and-filter-classic and https://www.elastic.co/docs/explore-analyze/discover/inspect-documents
- **Sentry Logs**: raw text is case-sensitive and matches `message` only; wildcards `*`; regex `message://^Timeout after \d//` (RE2, max 256 characters, logs only). — https://docs.sentry.io/product/explore/logs/ and https://docs.sentry.io/concepts/search/

#### 3.A.2 Structured filter (syntax)

- **Google Cloud Logs Explorer**: Logging query language. Operators `=`, `!=`, `>`, `<`, `>=`, `<=`, `:` (has), `:*` (exists), `=~`, `!~` (RE2, case-sensitive, unanchored). Precedence NOT > OR > AND; implicit AND between lines. Examples `severity>=ERROR`, `timestamp >= "2023-11-29T23:00:00Z"`. Functions `SEARCH()`, `sample(insertId, 0.25)`, `ip_in_net()`, `log_id()`, `source()`, `cast()`. Comments `--`. Maximum query length 20,000 characters. Filter menus above the editor: Resource, Log name, Severity, "Correlate by"; "Show query" toggle shows or hides the editor. — https://docs.cloud.google.com/logging/docs/view/logging-query-language and https://docs.cloud.google.com/logging/docs/view/building-queries
- **Datadog**: `@attr:value`; reserved `service:`, `status:`, `host:` without `@`; `AND` (default), `OR`, `-`; parentheses; wildcards `*`, `?`; ranges `@http.status_code:[400 TO 499]`, `@http.response_time:>100`; missing attribute `-@http.status_code:*`; `CIDR(@network.client.ip,13.0.0.0/8)`; attribute values case-sensitive; `#calculated_field`. Search bar: syntax highlighting, validation (for example "Missing closing parenthesis character"), autocomplete, raw search mode, "Ask" (natural language). — https://docs.datadoghq.com/logs/explorer/search_syntax/ and https://docs.datadoghq.com/logs/explorer/search/
- **Grafana Explore + Loki**: LogQL. Stream matchers `=`, `!=`, `=~`, `!~` (regex anchored); parsers `| json`, `| logfmt`, `| pattern`, `| regexp`, `| unpack`; label filters `| duration > 1m and bytes_consumed > 20MB`; formatting `line_format`, `label_format`, `drop`, `keep`, `decolorize`. — https://grafana.com/docs/loki/latest/query/log_queries/
- **Grafana Logs Drilldown**: filters built by clicking ("Include", "Add to filter"); same-field `=` filters are OR, different fields are AND; a link opens the same query in Explore. — https://grafana.com/docs/grafana-cloud/visualizations/simplified-exploration/logs/labels-and-fields/
- **Axiom**: query Builder "Where" with operators such as Equals, Starts with, Has, At least; and / or; "New Group". APL: `where`, `summarize count() by bin(_time, 4h)`, `limit 1000`. — https://axiom.co/docs/query-data/explore and https://axiom.co/docs/query-data/query-editor
- **Honeycomb**: query builder clauses SELECT, WHERE, GROUP BY, ORDER BY, LIMIT, HAVING. Operators `=`, `!=`, `starts-with`, `ends-with`, `exists`, `contains`, `in` (and negations), `>`, `>=`, `<`, `<=`. Default 100 rows, LIMIT up to 1000; graphs show the top 50 groups. — https://docs.honeycomb.io/investigate/query/build
- **Vercel runtime logs**: `field:value` in the search bar, e.g. `level:error`, `requestId:"…"`. Fields: route, requestPath, requestType, level, resource, host, deployment, deploymentId, method, cache, status, requestId, environment, branch, sessionId, traceId, invocationId. Sidebar filters: Timeline, Level, Route, Host, Deployment, Resource, Request Type, Request Method, Request Path, Cache, Status Code, Environment, Branch. — https://vercel.com/docs/logs/runtime
- **Better Stack**: `column operator value` with `AND` / `OR`, parentheses, implicit AND. Operators `=`, `!=`, `:` (contains), `!:`, `=~`, `!~`, `>=`, `<=`, `>`, `<`; `column=*` = exists. — https://betterstack.com/docs/logs/using-logtail/live-tail-query-language/
- **Kibana Discover**: KQL: `http.request.method: GET`, `status_code: (400 OR 401)`, `>=` / `<=`, `machine.os: win*`, `and` / `or` / `not`, e.g. `geoip.country_iso_code : US and products.taxless_price >= 75`. Lucene via query menu "Language: KQL" → "Lucene". "Add filter" (field, operator, value; also Query DSL). ES|QL mode as a piped language; table shows up to 1,000 rows by default. — https://www.elastic.co/docs/explore-analyze/query-filter/languages/kql, https://www.elastic.co/docs/explore-analyze/discover/search-and-filter-classic, https://www.elastic.co/docs/explore-analyze/discover/try-esql
- **Sentry Logs**: `key:value`, e.g. `severity:error`, `user.id:12345`, `trace_id:abc123def456`, `query.duration_ms:>1000`; `OR`, parentheses, `!` negation, `key:[a, b]`. — https://docs.sentry.io/product/explore/logs/ and https://docs.sentry.io/concepts/search/

#### 3.A.3 Filter from a field value (include / exclude)

- **Google Cloud Logs Explorer**: expand an entry, click a field value → "Show matching entries" / "Hide matching entries"; also "Pin to Fields pane" (not for time, high-cardinality fields such as insertId, or array-indexed paths). — https://docs.cloud.google.com/logging/docs/view/logs-explorer-interface
- **Datadog**: in the log side panel, attribute actions include "append the search with a value, either including or excluding it", add/remove column, create facet or measure. Exact menu labels: UNCONFIRMED. — https://docs.datadoghq.com/logs/explorer/side_panel/
- **Grafana Explore + Loki**: in Log details, a positive-filter and a negative-filter icon add an equality / inequality to the query; the active one toggles off; eye icon shows only that field; stats icon = ad-hoc statistics. — https://grafana.com/docs/grafana/latest/explore/logs-integration/
- **Grafana Logs Drilldown**: in log details "Filter for value", "Filter out value"; on label/field panels "Include" and "Add to filter"; on patterns "Include" / "Exclude". — https://grafana.com/docs/grafana-cloud/visualizations/simplified-exploration/logs/view-logs/
- **Axiom**: not documented on the fetched pages. — https://axiom.co/docs/query-data/query-results
- **Honeycomb**: on a value: "Show only where field is value", "Show only where field is not value", "Show only where field exists" / "does not exist", "Group by field". — https://docs.honeycomb.io/investigate/analyze/explore-events
- **Vercel runtime logs**: sidebar filters; a pasted Request ID becomes a filter (changelog). Click-a-value include/exclude: not documented. — https://vercel.com/docs/logs/runtime
- **Better Stack**: hover a log → "Filter by similar pattern" / "Exclude this pattern". Include/exclude on any field value: UNCONFIRMED. — https://betterstack.com/docs/logs/using-logtail/using-pattern-field/
- **Kibana Discover**: in the document flyout "hover over it in the Field or Value column and choose an action"; in ES|QL hover a value → "Filter for this" / "Filter out this" (writes a WHERE). Filter pills: "Exclude results" / "Include results", "Temporarily disable", "Pin across all apps", "Edit filter", "Delete". — https://www.elastic.co/docs/explore-analyze/discover/inspect-documents and https://www.elastic.co/docs/explore-analyze/discover/search-and-filter-classic
- **Sentry Logs**: not documented on the fetched pages. — https://docs.sentry.io/product/explore/logs/

#### 3.A.4 Facets with counts

- **Google Cloud Logs Explorer**: "Fields" pane with sections "Pinned", "System metadata", "Frequent fields". "The entries in this pane show exact counts of matching log entries."; estimates are marked when the volume is too large; "Clear" removes a selection. — https://docs.cloud.google.com/logging/docs/view/logs-explorer-interface
- **Datadog**: facet panel lists top values with counts; click a value or its checkbox; measures have a min/max slider; facets are searchable; "Showing xx of xx"; "Hide Facet". Recommended maximum 1,000 facets. — https://docs.datadoghq.com/logs/explorer/facets/
- **Grafana Explore + Loki**: no facet panel; "ad-hoc statistics" per field, computed over the displayed lines only. — https://grafana.com/docs/grafana/latest/explore/logs-integration/
- **Grafana Logs Drilldown**: "Labels" tab and "Fields" tab show a volume chart per label / field ("Select", "Include", "Add to filter"; layouts Grid / Rows; sort options); `detected_level`. Shown as charts, not a count list. — https://grafana.com/docs/grafana-cloud/visualizations/simplified-exploration/logs/labels-and-fields/
- **Axiom**: "Toggle fields panel" lists fields; value counts not documented. — https://axiom.co/docs/query-data/stream
- **Honeycomb**: no facet list; BubbleUp charts show value distributions of a selection against a baseline (max 75 values per chart). — https://docs.honeycomb.io/investigate/analyze/identify-outliers
- **Vercel runtime logs**: sidebar filter groups with a search box (for example "Search hosts..."); counts not documented. — https://vercel.com/docs/logs/runtime
- **Better Stack**: UNCONFIRMED (Live tail page not fetchable).
- **Kibana Discover**: field list sidebar with a search box; selecting a field name in classic mode shows "the top 10 values and the number of records used to calculate them"; ES|QL mode shows no top values. In Observability view (9.2+) a "Recommended" group starts with `log.level`, `service.name`, `host.name`. — https://www.elastic.co/docs/explore-analyze/discover/explore-fields
- **Sentry Logs**: no facet panel documented; "Aggregates" tab with "Group By". — https://docs.sentry.io/product/explore/logs/

#### 3.A.5 Time range selection and presets (typed shorthand)

- **Google Cloud Logs Explorer**: time-range selector with presets (the docs give only examples such as "Last 1 week"), custom start/end, or a range centred on a timestamp; holds the time zone setting. Disabled when the query itself has a `timestamp` restriction. "Jump to now". Full preset list and typed shorthand: not documented. — https://docs.cloud.google.com/logging/docs/view/building-queries
- **Datadog**: selector top right (e.g. "Past 15 minutes"). Typed: `5h`, `2d`, `3w`, `3 mo` (units m/min, h/hr, d, w, mo); `today`, `yesterday`, `week to date`, `month to date`, `last {unit}`, `N {units} ago`; fixed `Jan 1 - Jan 2`, `6:00 am - 1:00 pm`; Unix seconds or milliseconds. Up / Down arrow keys step the highlighted part. URL carries `from_ts`, `to_ts`, `live=true`. — https://docs.datadoghq.com/dashboards/guide/custom_time_frames/
- **Grafana Explore + Loki**: default last hour. Presets include "Last 5 minutes", "Last 30 minutes", "Last 12 hours", "Last 7 days", "Last 2 years", "Yesterday", "Today so far", "This week so far"; the preset search accepts typed `13h`. From/To accept `now-5m`, `now/d` (units s m h d w M Q y) then "Apply time range". Keys `t` then `c` copy the range, `t` then `v` paste, `t` then `-` zoom out, `t` then `+` zoom in. — https://grafana.com/docs/grafana/latest/dashboards/use-dashboards/
- **Grafana Logs Drilldown**: uses the same Grafana time picker. — https://grafana.com/docs/grafana-cloud/visualizations/simplified-exploration/logs/
- **Axiom**: "Quick range" presets (list not given), Start/End date, and natural language (`1 hour ago`, `last Monday at 3pm`); shows "Set in query" when the APL has `where _time >= ago(1d)`. — https://axiom.co/docs/query-data/explore
- **Honeycomb**: presets or custom range (list not given); "Compare to previous time period"; key `t` opens the selector. — https://docs.honeycomb.io/investigate/query/build and https://docs.honeycomb.io/get-started/honeycomb/keyboard-shortcuts
- **Vercel runtime logs**: Timeline presets (URL values) `past30Minutes` (default), `pastHour`, `past12Hours`, `pastDay`, `past3Days`, `pastWeek`, `past2Weeks`, `maximum`; custom `startDate` / `endDate`. Limited by plan retention: Hobby 1 hour, Pro 1 day, Enterprise 3 days, Observability Plus 30 days (14 consecutive days viewable). — https://vercel.com/docs/logs/runtime
- **Better Stack**: UNCONFIRMED.
- **Kibana Discover**: time filter with Quick select; "Commonly used" such as "Last 15 minutes", "Today", "Week to date"; from 9.5 presets "Last 24 hours", "Last 3 days", "Last 7 days", "Last 30 days", "Last 90 days", "Last 1 year"; each end is Absolute / Relative / Now; date math `now-15m`, `now/w`; "Refresh every" minimum 1 s (5 s on serverless). Without a time field it shows "All time". — https://www.elastic.co/docs/explore-analyze/query-filter/filtering and https://www.elastic.co/docs/explore-analyze/discover/search-and-filter-classic
- **Sentry Logs**: relative period or absolute dates (absolute dates disable auto-refresh). Look-back limited by plan: Developer 7 days, Team 14, Business 30. Preset list and typed shorthand: not documented. — https://docs.sentry.io/product/explore/logs/

#### 3.A.6 Histogram and drag-to-zoom

- **Google Cloud Logs Explorer**: "Timeline": bars coloured by severity (blue = Default/Debug/Info/Notice, yellow = Warning, red = Error and above). Drag the time handles, then "Run query"; arrows "Forward" / "Backward"; "Zoom in" / "Zoom out"; hover a bar → "Scroll to time" (no new query, URL updates) or "Zoom to time". "Timeline modifications are restricted to the past 30 days". "Collapse timeline". — https://docs.cloud.google.com/logging/docs/view/logs-explorer-interface
- **Datadog**: UNCONFIRMED in the fetched pages (the visualize page describes list / timeseries / top list, not drag-to-zoom on the bar above the list). — https://docs.datadoghq.com/logs/explorer/visualize/
- **Grafana Explore + Loki**: logs volume graph above the lines (full-range volume for Loki and Elasticsearch); drag horizontally on the graph to zoom, double-click to zoom out (standard time-series behaviour). — https://grafana.com/docs/grafana/latest/explore/logs-integration/ and https://grafana.com/docs/grafana/latest/dashboards/use-dashboards/
- **Grafana Logs Drilldown**: a volume chart per service, label and field; pattern graph. Drag-to-zoom not stated on the fetched pages. — https://grafana.com/docs/grafana-cloud/visualizations/simplified-exploration/logs/
- **Axiom**: event timeline ("Show chart"); drag across it to highlight a span, then "Zoom" or "Show events"; "Compare period" (e.g. `-1 day`). — https://axiom.co/docs/query-data/query-results
- **Honeycomb**: graphs/heatmaps above the results; drawing a box on a heatmap starts "BubbleUp Outliers". — https://docs.honeycomb.io/investigate/analyze/identify-outliers
- **Vercel runtime logs**: a "Timeline" filter exists; histogram and drag-to-zoom: not documented. — https://vercel.com/docs/logs/runtime
- **Better Stack**: a top histogram exists (the gear menu can hide it); drag-to-zoom: UNCONFIRMED. — https://betterstack.com/docs/logs/using-logtail/formatting-logs/
- **Kibana Discover**: chart above the table with "Auto interval" and "Add breakdown" (split by a field; drag a field onto the chart). Drag-to-zoom: UNCONFIRMED (not on the fetched pages). — https://www.elastic.co/docs/explore-analyze/discover/discover-get-started and https://www.elastic.co/docs/explore-analyze/discover/explore-fields
- **Sentry Logs**: charts "Area" / "Line" / "Bar", "Group By", "+ Add Chart". Drag-to-zoom: not documented. — https://docs.sentry.io/product/explore/logs/

#### 3.A.7 Live tail and pause / scroll behaviour

- **Google Cloud Logs Explorer**: "Stream logs". "Logs continue streaming until you select the scroll bar on the logs panel."; then a "Restart streaming" button appears; "Stop stream" ends it. Separate live tail by gcloud/API (Preview): 6,000 entries per minute per session, 60,000 per project across 10 open sessions, buffer window default 2 s (0–60 s). No sampling stated for the console stream. — https://docs.cloud.google.com/logging/docs/view/streaming-live-tailing and https://docs.cloud.google.com/logging/docs/view/logs-explorer-interface
- **Datadog**: choose "Live Tail" in the time range. "the Live Tail output is sampled when too many logs matching the query are flowing in"; "The sampling applied is uniformly random". Shows all ingested logs, indexed or not; 15-minute window. Pause on scroll / pause button: UNCONFIRMED from the Live Tail doc. — https://docs.datadoghq.com/logs/explorer/live_tail/ and https://docs.datadoghq.com/logs/troubleshooting/live_tail/
- **Grafana Explore + Loki**: "Live" button in the toolbar; new lines arrive at the bottom with a contrasting background; "Pause", "Resume", "Clear logs", "Stop". Auto-pause on scroll: not stated. — https://grafana.com/docs/grafana/latest/explore/logs-integration/
- **Grafana Logs Drilldown**: live tail not documented on the fetched pages.
- **Axiom**: Stream has two modes, "Live stream" (default) and "Time range"; a streaming button at the far right returns to live, clicking again pauses. Auto-pause and rate limits: not documented. — https://axiom.co/docs/query-data/stream
- **Honeycomb**: not documented (no live tail).
- **Vercel runtime logs**: "Live mode" (`live=true`); refreshes "every ~5 seconds without clearing existing logs"; a "Show New Logs" button. Pause: not documented. — https://vercel.com/docs/logs/runtime and https://vercel.com/changelog/improved-live-mode-in-runtime-logs
- **Better Stack**: the product is named "Live tail"; pause/scroll behaviour UNCONFIRMED (page 404).
- **Kibana Discover**: no live tail; auto-refresh only ("Refresh every", minimum 1 s; 5 s on serverless). — https://www.elastic.co/docs/explore-analyze/query-filter/filtering
- **Sentry Logs**: "Auto-refresh" toggle. Needs descending time sort and a relative period. Switched off automatically at 100 logs per second, after 10 minutes, on a fetch error, in the Aggregates view, and with absolute dates. — https://docs.sentry.io/product/explore/logs/

#### 3.A.8 Viewing a whole entry

- **Google Cloud Logs Explorer**: "Expand" inline, as a nested field tree; "Copy" menu ("copy a log in JSON, or a link to the log"); "Investigate log" (Gemini, Preview). Copy of a single path or value: not documented. — https://docs.cloud.google.com/logging/docs/view/logs-explorer-interface
- **Datadog**: side panel. Upper part = context (tags such as host, service), lower part = content shown as JSON attributes; tabs "Trace" and "Metrics" (30-minute window around the log). — https://docs.datadoghq.com/logs/explorer/side_panel/
- **Grafana Explore + Loki**: click a line → "Log details", mode "Inline" (default) or "Sidebar"; fields grouped "Indexed Labels", "Parsed fields", "Structured Metadata"; links. — https://grafana.com/docs/grafana/latest/explore/logs-integration/
- **Grafana Logs Drilldown**: "Show log details" / "Hide log details"; "Anchor to the right" or "Display inline"; search box "Search field names and values"; per-field copy icon; whole list as "Logs", "Table" or "JSON" view. — https://grafana.com/docs/grafana-cloud/visualizations/simplified-exploration/logs/view-logs/
- **Axiom**: event details slide-out panel; copy single field values or the whole event as JSON; raw view; "Navigate up" / "Navigate down"; "Fit panel to results" / "Fit panel to viewport height"; "Show nulls" / "Hide nulls". — https://axiom.co/docs/query-data/query-results
- **Honeycomb**: expand a row inline, or "Expand in drawer" (Event Details drawer, "Fields" tab); value menu has "Copy field name" and "Copy value". Views "Table" and "Log Lines". — https://docs.honeycomb.io/investigate/analyze/explore-events
- **Vercel runtime logs**: right sidebar per request: Request Method, Path, Time, Status, Host, Request Id, Events, Outgoing Requests, Log Messages. Logs are grouped per request. Limits: 256 lines per request, 256 KB per line, 1 MB per request. — https://vercel.com/docs/logs/runtime
- **Better Stack**: UNCONFIRMED.
- **Kibana Discover**: "View details" opens a flyout listing every field and value; search fields or values; filter by field type; pin a field; "Hide null fields"; "Selected only". Table "View mode": "Table" / "JSON"; JSON view has "Expand all", "Collapse all", "Copy all", lines shown 10–200 (default 50), "Hide nulls", "Wrap lines"; copy a field, nested object or whole document from the tree. — https://www.elastic.co/docs/explore-analyze/discover/inspect-documents and https://www.elastic.co/docs/explore-analyze/discover/document-explorer
- **Sentry Logs**: expand a log inline to see all properties; add a property as a column. — https://docs.sentry.io/product/explore/logs/

#### 3.A.9 Surrounding context

- **Google Cloud Logs Explorer**: no "N lines before/after". Nearest: "Pin" an entry, then the pin menu "Same resource.type", "Same resource.labels", "Same trace", "Show all" shows the entries around it in time; timeline pin: "Scroll to log entry", "Zoom to log entry", "Unpin". — https://docs.cloud.google.com/logging/docs/view/logs-explorer-interface
- **Datadog**: "View in context" shows the log lines just before and after, even when they do not match the filter; scoped by Hostname, Service, filename, container_id. Line count: not stated. — https://docs.datadoghq.com/logs/explorer/side_panel/
- **Grafana Explore + Loki**: line menu "Show context"; options "Context time window", "Wrap lines", "Open in split view". Line count: not stated. — https://grafana.com/docs/grafana/latest/explore/logs-integration/
- **Grafana Logs Drilldown**: line menu "Show context". — https://grafana.com/docs/grafana-cloud/visualizations/simplified-exploration/logs/view-logs/
- **Axiom**: "View in context" opens the event in Stream at its time. — https://axiom.co/docs/query-data/query-results
- **Honeycomb**: not documented for logs (the trace waterfall plays this role).
- **Vercel runtime logs**: not documented (all lines of one request are shown together).
- **Better Stack**: UNCONFIRMED.
- **Kibana Discover**: "View surrounding documents" (classic mode only, needs a time field) "shows the documents before and after it"; "Only pinned filters stay active in this view." Default count and load-more labels: UNCONFIRMED. — https://www.elastic.co/docs/explore-analyze/discover/inspect-documents
- **Sentry Logs**: not documented.

#### 3.A.10 Trace / request correlation

- **Google Cloud Logs Explorer**: trace icon and latency chip on entries with a trace; menu "View trace details" (only when `traceSampled` is true), "View in Trace", "Show all logs for this trace", "Show only traced requests". "Correlate by" a parent log (e.g. request_log) nests child entries under the request ("Expand this log entry"). — https://docs.cloud.google.com/logging/docs/view/correlate-logs
- **Datadog**: "Trace" tab in the side panel; "View Trace Details". — https://docs.datadoghq.com/logs/explorer/side_panel/
- **Grafana Explore + Loki**: data links / correlations appear as links in Log details. — https://grafana.com/docs/grafana/latest/explore/logs-integration/
- **Grafana Logs Drilldown**: not documented on the fetched pages.
- **Axiom**: logs need `trace_id` and `span_id`; click a trace ID → waterfall; "Logs" tab in the trace; "Search in other dataset"; command menu "Look up trace". — https://axiom.co/docs/query-data/traces
- **Honeycomb**: click a point on a graph → "View trace"; "Traces" tab (up to 10 slowest); `trace.trace_id` is a link in the events table; logs appear in the "Span Events" tab when they carry trace ID and span ID in the same dataset; a trace shows at most 32,000 spans. — https://docs.honeycomb.io/investigate/analyze/explore-traces and https://docs.honeycomb.io/investigate/debug/log-data-in-honeycomb
- **Vercel runtime logs**: logs are grouped per request; filters `requestId:`, `traceId:`, `sessionId:`, `invocationId:`. — https://vercel.com/docs/logs/runtime
- **Better Stack**: the same `trace_id` links logs and traces; "Logs & events" from the trace view. — https://betterstack.com/docs/logs/tracing/
- **Kibana Discover**: not documented on the fetched pages.
- **Sentry Logs**: a trace link on a log opens the "Trace View"; filter `trace_id:…`. — https://docs.sentry.io/product/explore/logs/

#### 3.A.11 Saved views / queries and history

- **Google Cloud Logs Explorer**: "Query library" with tabs "Recent" (last 10,000 unique queries over 30 days; actions Stream, Run, View, Save), "Saved" (Private / Shared; Run, Stream, Edit, Delete), "Suggested", "Library". Save dialog: Name (max 64 characters), Description, "Include summary fields", "Truncate summary fields", "Share with project", "Save query". — https://docs.cloud.google.com/logging/docs/view/building-queries
- **Datadog**: "Saved Views" keep the query, time range (live ranges stay live), visualization and facet subset; a default view; star; share by short link; integration views are read-only. Search bar keeps the 100 most recent searches. — https://docs.datadoghq.com/logs/explorer/saved_views/ and https://docs.datadoghq.com/logs/explorer/search/
- **Grafana Explore + Loki**: "Query history" kept two weeks (starred items exempt); tabs "Query history", "Starred", "Settings"; add a comment, copy query, copy shortened link, search, add to saved queries. — https://grafana.com/docs/grafana/latest/explore/query-management/
- **Grafana Logs Drilldown**: not documented on the fetched pages (state lives in the URL).
- **Axiom**: "Save" (name suggested by AI), "Replace existing"; saved queries are visible to all members of the organisation; recent queries under Query > Home; Stream "Save search". History limit: not documented. — https://axiom.co/docs/query-data/save-export-query
- **Honeycomb**: "Query History" (a team timeline), "Recent Queries", "My Saved Queries", "Team's Saved Queries". — https://docs.honeycomb.io/reference/honeycomb-ui/history
- **Vercel runtime logs**: recent queries are saved per project (changelog). Saved views: not documented. — https://vercel.com/changelog/redesigned-search-and-filtering-for-runtime-logs
- **Better Stack**: UNCONFIRMED.
- **Kibana Discover**: "Save" a Discover session (Title, Description, Tags, "Store time with Discover session", "Add to dashboard"); all open tabs are saved; "Open session"; "Save as". Saved queries and ES|QL history: not on the fetched page. — https://www.elastic.co/docs/explore-analyze/discover/save-open-search
- **Sentry Logs**: "Save as" (query, dashboard widget, monitor); "All Queries", "Starred Queries". — https://docs.sentry.io/product/explore/logs/

#### 3.A.12 Pattern grouping / de-duplication

- **Google Cloud Logs Explorer**: "Hide similar entries" in the results toolbar (mentioned only in passing); "To find patterns in your log entries by using summary fields, select Manage summary fields". A pattern view: not documented. — https://docs.cloud.google.com/logging/docs/view/logs-explorer-interface
- **Datadog**: "Group into" → "Patterns": clusters on `message`, grouped by Status and Service, computed on 10,000 log samples; varying parts highlighted in yellow; a pattern side panel with samples, a parsing rule and "view all". — https://docs.datadoghq.com/logs/explorer/analytics/patterns/
- **Grafana Explore + Loki**: Deduplication "None", "Exact", "Numbers", "Signature". — https://grafana.com/docs/grafana/latest/explore/logs-integration/
- **Grafana Logs Drilldown**: "Patterns" tab: "Patterns are ephemeral and are only mined from the previous three hours of your logs."; `<_>` placeholders; "Search patterns"; pattern graph; "Include" / "Exclude". Needs the Loki pattern ingester. — https://grafana.com/docs/grafana-cloud/visualizations/simplified-exploration/logs/patterns/
- **Axiom**: not documented.
- **Honeycomb**: not documented (a Home "Logs view" lists top messages).
- **Vercel runtime logs**: not documented.
- **Better Stack**: a `_pattern` field (MD5 of the normalised message template); hover a log → "Filter by similar pattern" / "Exclude this pattern"; "Mark as spam". — https://betterstack.com/docs/logs/using-logtail/using-pattern-field/
- **Kibana Discover**: "Patterns" tab (classic mode only; Platinum licence or higher) using the categorize text aggregation; "Filter for patterns in Discover" / "Filter out patterns in Discover". — https://www.elastic.co/docs/explore-analyze/discover/run-pattern-analysis-discover
- **Sentry Logs**: not documented.

#### 3.A.13 Column customising

- **Google Cloud Logs Explorer**: no free columns; "summary fields" shown as chips in the line. Preferences > "Manage summary fields": "Custom summary fields", "Truncate custom summary fields", "Hide or show default summary fields", "Apply"; "Hide summary field"; "Show summary chips". Time column format: "Date, time, and timezone", "Date and time (default)", "Time only". — https://docs.cloud.google.com/logging/docs/view/logs-explorer-interface
- **Datadog**: add a column from the facet panel or the side panel; sort, move, remove from the header row; "Options" button; columns are stored in Saved Views. — https://docs.datadoghq.com/logs/explorer/visualize/
- **Grafana Explore + Loki**: eye icon in Log details shows only chosen fields; a table view exists. — https://grafana.com/docs/grafana/latest/explore/logs-integration/
- **Grafana Logs Drilldown**: "Table" view: add/remove columns, sort, resize, wrap. — https://grafana.com/docs/grafana-cloud/visualizations/simplified-exploration/logs/view-logs/
- **Axiom**: "Dataset columns", "Fit columns", "Show event" (one column for the event or one column per field); drag column borders. — https://axiom.co/docs/query-data/query-results
- **Honeycomb**: "Fields" panel; "Add column to table" / "Remove column from table"; "Add field to line"; drag to reorder; resize; "Δ Time" column. — https://docs.honeycomb.io/investigate/query/customize-results
- **Vercel runtime logs**: not documented.
- **Better Stack**: `⋯` next to the Message column → "Configure" a template such as `LEVEL: {level}, PID: {context.system.pid}`; `+` adds a custom column (JSON path or ClickHouse SQL). — https://betterstack.com/docs/logs/using-logtail/formatting-logs/
- **Kibana Discover**: plus icon next to a field or drag it into the table (replaces the "Summary" column); drag headers, "Move left" / "Move right", "Columns" menu, resize, "Remove field from table"; "Sort fields". Display options: "Max header cell lines", "Body cell lines", sample size 10–10,000 (default 500), rows per page (default 100). — https://www.elastic.co/docs/explore-analyze/discover/document-explorer and https://www.elastic.co/docs/explore-analyze/discover/explore-fields
- **Sentry Logs**: add properties as columns from an expanded log. — https://docs.sentry.io/product/explore/logs/

#### 3.A.14 Wrap vs single line

- **Google Cloud Logs Explorer**: Preferences > Format > "Wrap lines" shows up to 10 lines per entry; default is one line. — https://docs.cloud.google.com/logging/docs/view/logs-explorer-interface
- **Datadog**: "Options" button controls content height and content display; exact labels and line counts UNCONFIRMED. — https://docs.datadoghq.com/logs/explorer/visualize/
- **Grafana Explore + Loki**: "Disable line wrapping", "Enable line wrapping", "Enable line wrapping and prettify JSON". — https://grafana.com/docs/grafana/latest/explore/logs-integration/
- **Grafana Logs Drilldown**: line wrapping "Disabled" / "Enabled" / "Enabled with JSON formatting". — https://grafana.com/docs/grafana-cloud/visualizations/simplified-exploration/logs/view-logs/
- **Axiom**: "Wrap lines". — https://axiom.co/docs/query-data/query-results
- **Honeycomb**: key `w`; display setting "Line wrap log lines". — https://docs.honeycomb.io/get-started/honeycomb/keyboard-shortcuts
- **Vercel runtime logs**: not documented.
- **Better Stack**: gear icon: how long messages are displayed, and a denser layout. Exact labels UNCONFIRMED. — https://betterstack.com/docs/logs/using-logtail/formatting-logs/
- **Kibana Discover**: "Body cell lines": Auto or Custom (up to 20); "Max header cell lines" (custom up to 5); "Wrap lines" in JSON view. — https://www.elastic.co/docs/explore-analyze/discover/document-explorer
- **Sentry Logs**: not documented.

#### 3.A.15 Multi-line stack traces

- **Google Cloud Logs Explorer**: not documented for the viewer (only "Wrap lines", up to 10 lines).
- **Datadog**: `@error.stack` is one of the four attributes searched by a bare term; display of stack traces UNCONFIRMED. — https://docs.datadoghq.com/logs/explorer/search_syntax/
- **Grafana Explore + Loki**: "Escape newlines" / "Remove escaping" turns `\n` inside a line into real line breaks. — https://grafana.com/docs/grafana/latest/explore/logs-integration/
- **Grafana Logs Drilldown**: "Unescape newlines". — https://grafana.com/docs/grafana-cloud/visualizations/simplified-exploration/logs/view-logs/
- **Axiom**: not documented.
- **Honeycomb**: not documented.
- **Vercel runtime logs**: limits only: 256 KB per line, 256 lines per request. — https://vercel.com/docs/logs/runtime
- **Better Stack**: ANSI colours are rendered; stack traces UNCONFIRMED. — https://betterstack.com/docs/logs/using-logtail/formatting-logs/
- **Kibana Discover**: not documented on the fetched pages.
- **Sentry Logs**: not documented.

#### 3.A.16 Highlighting matches

- **Google Cloud Logs Explorer**: Actions > "Highlight in results": "Enter text to be highlighted in your query results." (separate from the query). — https://docs.cloud.google.com/logging/docs/view/logs-explorer-interface
- **Datadog**: UNCONFIRMED (only syntax highlighting of the search bar, and yellow variable parts in Patterns, are documented).
- **Grafana Explore + Loki**: keywords from the query are highlighted; "Plain text" / "Highlight text" (syntax colours); level colours (critical purple, error red, warning yellow, info blue, debug gray, trace light blue). — https://grafana.com/docs/grafana/latest/explore/logs-integration/
- **Grafana Logs Drilldown**: a highlighting control and client-side search in the list. — https://grafana.com/docs/grafana-cloud/visualizations/simplified-exploration/logs/view-logs/
- **Axiom**: search in results with Cmd/Ctrl+F, matches highlighted, Enter next, Shift+Enter previous; "Highlight severity" (red / amber / gray bar). — https://axiom.co/docs/query-data/query-results
- **Honeycomb**: "Search within events" highlights matches with a count; "Highlight full event" / "Automatically highlight"; severity colours. — https://docs.honeycomb.io/investigate/analyze/explore-events
- **Vercel runtime logs**: not documented.
- **Better Stack**: UNCONFIRMED.
- **Kibana Discover**: "Find in table" "highlights matches across all loaded results and pages"; Enter next, Shift+Enter previous. Highlight of query terms: not on the fetched pages. — https://www.elastic.co/docs/explore-analyze/discover/inspect-documents
- **Sentry Logs**: not documented.

#### 3.A.17 Copy (line, message, JSON, link)

- **Google Cloud Logs Explorer**: entry "Copy" menu: the log as JSON, or a link to the log. — https://docs.cloud.google.com/logging/docs/view/logs-explorer-interface
- **Datadog**: side panel Share → "Copy to clipboard" (Ctrl+C / Cmd+C) copies the log JSON; "Share Event". — https://docs.datadoghq.com/logs/explorer/side_panel/
- **Grafana Explore + Loki**: "Copy log line", "Copy shortlink". — https://grafana.com/docs/grafana/latest/explore/logs-integration/
- **Grafana Logs Drilldown**: "Copy log line message", "Copy log line contents as JSON", "Copy link to log line"; copy icon per field. — https://grafana.com/docs/grafana-cloud/visualizations/simplified-exploration/logs/view-logs/
- **Axiom**: "Copy JSON", "Copy link to event", copy single field values; "Copy results". — https://axiom.co/docs/query-data/query-results
- **Honeycomb**: "Copy field name", "Copy value". — https://docs.honeycomb.io/investigate/analyze/explore-events
- **Vercel runtime logs**: copy the browser URL; copy buttons not documented. — https://vercel.com/docs/logs/runtime
- **Better Stack**: UNCONFIRMED.
- **Kibana Discover**: select rows → "Selected" menu: "Copy selection as text", "Copy documents as JSON" ("Copy results as JSON" in ES|QL), "Copy selection as Markdown" (9.3+); cell hover "Copy value"; flyout "Copy link". — https://www.elastic.co/docs/explore-analyze/discover/copy-and-share-documents
- **Sentry Logs**: not documented.

#### 3.A.18 Export (CSV / JSON, limits)

- **Google Cloud Logs Explorer**: Actions > "Download": CSV or JSON; to the computer, Google Drive, or a new tab; "Maximum log entries" up to 10,000. — https://docs.cloud.google.com/logging/docs/view/logs-explorer-interface
- **Datadog**: CSV: up to 100,000 logs, 300 patterns, 500 transactions; API 5,000 per response; "Save to notebook"; copy as cURL. — https://docs.datadoghq.com/logs/explorer/export/
- **Grafana Explore + Loki**: "Download" as TXT, JSON or CSV (the loaded lines). — https://grafana.com/docs/grafana/latest/explore/logs-integration/
- **Grafana Logs Drilldown**: "Download logs" as txt, JSON or CSV. — https://grafana.com/docs/grafana-cloud/visualizations/simplified-exploration/logs/view-logs/
- **Axiom**: "Copy results" / "Download results" as JSON, CSV, TOON (structured), TOON (list). Limits: not documented. — https://axiom.co/docs/query-data/save-export-query
- **Honeycomb**: "Export data" dialog; "Export displayed fields only"; CSV or JSON; maximum 1,000 rows. — https://docs.honeycomb.io/reference/honeycomb-ui/query/query-results
- **Vercel runtime logs**: no export in the interface documented; Log Drains for sending logs elsewhere. — https://vercel.com/docs/logs/runtime
- **Better Stack**: UNCONFIRMED.
- **Kibana Discover**: Export → CSV ("Generate CSV", queued as a report, columns = table columns). Stack 9.3+: 10,000 rows or 250 MB by default (`xpack.reporting.csv.maxRows`, `xpack.reporting.csv.maxSizeBytes`); serverless classic: 100,000 rows or 250 MB. "Export JSON" exports the session definition, not the rows. — https://www.elastic.co/docs/explore-analyze/discover/export-discover-session
- **Sentry Logs**: "Export Data": CSV or JSONL, up to 10,000 log lines; "All Columns" only for JSONL. — https://docs.sentry.io/product/explore/logs/

#### 3.A.19 Permalink to one entry

- **Google Cloud Logs Explorer**: Copy → link to the log; the entry is pinned for whoever opens it. "Share link" gives a shortened URL with an absolute time range. — https://docs.cloud.google.com/logging/docs/view/logs-explorer-interface
- **Datadog**: "Share Event" in the side panel; Saved View short link. The form of a per-entry URL: UNCONFIRMED. — https://docs.datadoghq.com/logs/explorer/side_panel/
- **Grafana Explore + Loki**: "Copy shortlink" on a line: absolute time range, scrolls to the line and highlights it in blue; short links are `/goto/:uid`. — https://grafana.com/docs/grafana/latest/explore/logs-integration/
- **Grafana Logs Drilldown**: "Copy link to log line"; "Pin log" / "Unpin log". — https://grafana.com/docs/grafana-cloud/visualizations/simplified-exploration/logs/view-logs/
- **Axiom**: "Copy link to event"; for a query "Copy link with relative time" / "Copy link with absolute time". — https://axiom.co/docs/query-data/query-results
- **Honeycomb**: links are to queries: Share → "Get Template Link" → "Copy link". Link to one event: not documented. — https://docs.honeycomb.io/investigate/collaborate/share-query
- **Vercel runtime logs**: the URL holds the selection (`selectedLogId` parameter). — https://vercel.com/docs/logs/runtime
- **Better Stack**: UNCONFIRMED.
- **Kibana Discover**: flyout "Copy link" (serverless, Stack 9.6+): reopens Discover with that document's flyout open, always with an absolute time range; in ES|QL the query must return `_id` and `_index`. Classic mode also has "View single document" (a bookmarkable page). — https://www.elastic.co/docs/explore-analyze/discover/copy-and-share-documents
- **Sentry Logs**: not documented (a row can be pinned with the push-pin icon). — https://docs.sentry.io/product/explore/logs/

#### 3.A.20 Keyboard navigation (actual keys)

- **Google Cloud Logs Explorer**: only Enter to run the query is documented. — https://docs.cloud.google.com/logging/docs/view/building-queries
- **Datadog**: Cmd/Ctrl+C copies the open log as JSON; arrow keys step the time field; dark mode `Ctrl+Opt+D` / `Ctrl+Alt+D`. Row navigation keys: UNCONFIRMED (shortcuts page 404). — https://docs.datadoghq.com/logs/explorer/side_panel/
- **Grafana Explore + Loki**: `?` lists shortcuts; `Ctrl+K` command palette; `t` then `c` / `v` / `-` / `+` for the time range. Keys to move between log lines: not documented. — https://grafana.com/docs/grafana/latest/dashboards/use-dashboards/
- **Grafana Logs Drilldown**: not documented.
- **Axiom**: Cmd/Ctrl+K command menu; Cmd/Ctrl+F search in results, Enter next, Shift+Enter previous; "Navigate up" / "Navigate down" buttons in event details (keys not stated). — https://axiom.co/docs/console/command-menu and https://axiom.co/docs/query-data/query-results
- **Honeycomb**: `?` help; `j` previous event, `k` next event (in the Event Details drawer); `t` time selector; `u` UTC toggle; `w` wrap; Shift+Enter or Cmd+Enter run query; Cmd+Z / Cmd+Shift+Z undo / redo; also `h`, `n`, `q`, `d`, `o`, `m`, `l`. — https://docs.honeycomb.io/get-started/honeycomb/keyboard-shortcuts
- **Vercel runtime logs**: not documented.
- **Better Stack**: UNCONFIRMED.
- **Kibana Discover**: Enter / Shift+Enter in "Find in table"; sidebar field reorder with Tab, Space, Enter, Up/Down, Esc; title rename Enter / Esc. Row navigation keys: not documented. — https://www.elastic.co/docs/explore-analyze/discover/inspect-documents
- **Sentry Logs**: not documented.

#### 3.A.21 Time zone and relative / absolute time toggle

- **Google Cloud Logs Explorer**: the time zone is set inside the time-range selector; Time column formats "Date, time, and timezone", "Date and time (default)", "Time only". A relative ("5 min ago") display: not documented. — https://docs.cloud.google.com/logging/docs/view/logs-explorer-interface
- **Datadog**: Personal Settings > Preferences: time zone and 12/24-hour; queries run in UTC, selection shown in the browser's zone. — https://docs.datadoghq.com/account_management/ and https://docs.datadoghq.com/dashboards/guide/custom_time_frames/
- **Grafana Explore + Loki**: "Change time settings" in the time picker (Timezone, Fiscal year); default = browser; timestamps hidden / milliseconds / nanoseconds. — https://grafana.com/docs/grafana/latest/dashboards/use-dashboards/
- **Grafana Logs Drilldown**: a timestamp format control. — https://grafana.com/docs/grafana-cloud/visualizations/simplified-exploration/logs/view-logs/
- **Axiom**: not documented.
- **Honeycomb**: key `u` toggles UTC; "Δ Time" column. — https://docs.honeycomb.io/get-started/honeycomb/keyboard-shortcuts
- **Vercel runtime logs**: "All displayed dates and times are in UTC." — https://vercel.com/docs/logs/runtime
- **Better Stack**: UNCONFIRMED.
- **Kibana Discover**: time zone through Advanced settings; each end of the range can be Absolute, Relative or Now. — https://www.elastic.co/docs/explore-analyze/query-filter/filtering
- **Sentry Logs**: not documented.

#### 3.A.22 Dark mode / density

- **Google Cloud Logs Explorer**: not documented.
- **Datadog**: dark mode with `Ctrl+Opt+D` / `Ctrl+Alt+D`, and a "System" option. Density: UNCONFIRMED. — https://docs.datadoghq.com/account_management/
- **Grafana Explore + Loki**: themes Dark, Light (and experimental ones) in preferences; log font "Small font" / "Large font". — https://grafana.com/docs/grafana/latest/administration/organization-preferences/ and https://grafana.com/docs/grafana/latest/explore/logs-integration/
- **Grafana Logs Drilldown**: a font size control. — https://grafana.com/docs/grafana-cloud/visualizations/simplified-exploration/logs/view-logs/
- **Axiom**: the command menu can "switch between light and dark themes". Density: not documented. — https://axiom.co/docs/console/command-menu
- **Honeycomb**: a dark mode is mentioned in the 2026 interface refresh; where to switch it: not documented. — https://docs.honeycomb.io/get-started/honeycomb/2026-ui-refresh
- **Vercel runtime logs**: not documented.
- **Better Stack**: gear icon offers a denser layout and hiding the top histogram. Dark mode: UNCONFIRMED. — https://betterstack.com/docs/logs/using-logtail/formatting-logs/
- **Kibana Discover**: table display option "Density". Dark mode: UNCONFIRMED. — https://www.elastic.co/docs/explore-analyze/discover/document-explorer
- **Sentry Logs**: not documented.

#### 3.A.23 Vendor posts that say why (short quotes)

1. **Datadog**, "Log Patterns: Automatically cluster your logs for faster investigation" (Oct 18 2018, Renaud Boutet) — https://www.datadoghq.com/blog/log-patterns/
   - "To help you immediately surface useful information from large volumes of logs, we developed Log Patterns."
   - "This new view automatically analyzes your logs in real time and groups them into clusters based on common patterns."
2. **Datadog**, "Search and analyze unsampled logs in real time with Live Tail" (Jul 19 2023) — https://www.datadoghq.com/blog/live-tail-log-management/
   - "Live Tail gives you visibility into all of your logs"
   - "it enables you to view and query all ingested logs for troubleshooting and analysis without any pressure to retain them."
3. **Grafana**, "Find your logs data with Explore Logs: No LogQL required!" (Apr 9 2024, Mat Ryer and Steven Dungan) — https://grafana.com/blog/2024/04/09/find-your-logs-data-with-explore-logs-no-logql-required/
   - "If only you could take advantage of all the great benefits Loki + Grafana provides, without needing to learn LogQL."
   - "Explore Logs creates a log volume chart for each label, allowing you to easily see which are the most active."
4. **Grafana**, "From multi-line queries to no-code investigations: meeting Grafana users where they are" (Oct 23 2024, Jen Villa) — https://grafana.com/blog/from-multi-line-queries-to-no-code-investigations-meeting-grafana-users-where-they-are/
   - "Getting developers to learn observability query languages is one of the biggest blockers to adopting observability."
   - "We find the push-to-start, no-code experience of the Explore apps is particularly appealing to new users."
5. **Sentry**, "Structured Logs are Generally Available" (Sep 3 2025, Dhrumil Parekh) — https://blog.sentry.io/logs-generally-available/
   - "make them useful for real debugging, not just another high-volume text storage"
   - "Some have even stopped SSHing into servers just to grep through raw log files entirely."
6. **Sentry**, "Logs in Sentry: Now in Open Beta" (May 20 2025) — https://blog.sentry.io/logs-in-sentry-open-beta/
   - "What none of them really do is integrate logs directly into your debugging workflow."
7. **Elastic**, "The evolution of Discover in Kibana" (Oct 12 2022, Matthias Wilhelm) — https://www.elastic.co/blog/the-evolution-of-discover-in-kibana
   - "Lots of users requested to be able to configure the widths of the table’s columns."
   - "It was confusing when using the classic table, and confusion is a bug that needs to be fixed."
8. **Elastic Observability Labs**, "Kibana log analysis: Find the replica behind an error spike" — https://www.elastic.co/observability-labs/blog/error-spike-root-cause-kibana-logs
   - "Discover opens the lines written immediately before and after that error, with the newest first." (on "View surrounding documents"; the post also says patterns use a random sample above 50,000 documents)
9. **Honeycomb**, "Introducing AI BubbleUp" (Kale Bogdanovs) — https://www.honeycomb.io/blog/introducing-ai-bubbleup
   - "BubbleUp has always been the fastest way to figure out what a group of outliers have in common."
   - "dimensions with very high cardinality, like user ID, may not have a meaningful ‘baseline’"
10. **Honeycomb docs** on BubbleUp — https://docs.honeycomb.io/investigate/analyze/identify-outliers
    - "BubbleUp works best when the data in the selection contrasts the data in the baseline."
11. **Grafana docs**, Logs Drilldown overview — https://grafana.com/docs/grafana-cloud/visualizations/simplified-exploration/logs/
    - "You no longer need to be an SRE wizard to get value from your logs."
12. **Vercel changelog**, "Improved Live Mode in Runtime Logs" (Aug 5 2024) — https://vercel.com/changelog/improved-live-mode-in-runtime-logs
    - "every ~5 seconds without clearing existing logs"
13. **Vercel changelog**, "Redesigned search and filtering for runtime logs" (Feb 18 2026) — https://vercel.com/changelog/redesigned-search-and-filtering-for-runtime-logs
    - No verbatim quote obtained. Content: filters shown as pills, suggestions taken from the log data, recent queries kept per project, a pasted Request ID becomes a filter.
14. **Axiom**: no design-rationale post found (only https://axiom.co/changelog). UNCONFIRMED.
15. **Better Stack, Google Cloud**: no design-rationale post found. UNCONFIRMED.

### 3.B Terminal and desktop tools

"ABSENT" = the tool's own documents were read and the capability is not there. "n/a" = left to the terminal or pager.

#### 3.B.1 lnav

Sources: https://docs.lnav.org/en/latest/hotkeys.html , https://docs.lnav.org/en/latest/usage.html , https://docs.lnav.org/en/latest/ui.html , https://lnav.org/features

1. Free text search: `/` regular expression, "Searches are done as you type".
2. Structured filter: `;` opens SQL over the log ("Log files are directly used as the backing for SQLite virtual tables."); `:filter-expr`.
3. Filter from a field value: "filter in" / "filter out" by pattern (`Shift+i`, `Shift+o` in the filter panel); from a clicked value UNCONFIRMED.
4. Facets with counts: ABSENT as a panel (possible by SQL).
5. Time range and presets: no picker; `:goto <time>`, and keys to move by time: `d`/`D` 24 hours, `1`–`6` ten-minute marks, `7`/`8` minute.
6. Histogram and zoom: `i` histogram view ("a stacked bar chart of messages over time"), `z`/`Z` zoom; no drag.
7. Live tail and pause: new lines load by themselves; `=` "Pause/unpause loading of new file data."
8. Whole entry: `P` pretty-print view of JSON/XML; `p` shows parsed fields.
9. Surrounding context: "The :filter-context command sets the number of context messages to show."
10. Trace / request correlation: `o`/`O` "Forward/backward through log messages with a matching "opid" field".
11. Saved views, history: session saved and restored automatically; named searches.
12. Pattern grouping: UNCONFIRMED.
13. Columns: `x` hides fields; no column table in the log view.
14. Wrap: `Ctrl+w` "Toggle word-wrap."
15. Multi-line: treated as one message; `{`/`}` jump between message starts.
16. Match highlighting: yes; errors red, warnings yellow; scrollbar marks them.
17. Copy: `m` mark, `c` "Copy marked lines to the clipboard".
18. Export: commands to write marked lines or SQL results to a file (not on the pages read: UNCONFIRMED).
19. Permalink: n/a (files).
20. Keyboard: complete; the best-liked part: `e`/`E` "Next/previous error", `w`/`W` warning, `n`/`N` next hit, `u`/`U` bookmark, `g`/`G` top/bottom.
21. Time zone, relative time: "Timestamps in log messages will be rewritten to the local timezone"; `T` elapsed time from a bookmark.
22. Theme, density: themes; `Esc` compact interface.

Users: "it's worth it just for the navigation helpers alone"; "I should be able to pull up a list of all filters that are currently active"; "I didn't understand all the colors and what I could do at each point." https://news.ycombinator.com/item?id=40703892

#### 3.B.2 hl

Source: https://github.com/pamburus/hl

1. Free text search: ABSENT (done in the pager, `less`).
2. Structured filter: `-f key=value`, and `--query 'level > info or status-code >= 400 or duration > 0.5'`; `-l e` for level.
3. Include / exclude by value: `-f component=tsdb`, `-f component!=tsdb`, `~=` contains.
4. Facets: ABSENT.
5. Time range: `--since` / `--until` with "shortcuts like `today`, `yesterday`, `friday`, or relative offsets such as `-3h` or `-14d`."
6. Histogram: ABSENT.
7. Live tail: `-F` "live, timestamp-sorted message updates across multiple sources"; pause n/a.
8. Whole entry: fields printed after the message; `-x always` "Expand all fields into structured multi-line format."
9. Context: ABSENT. 10. Correlation: by `-f trace-id=…` only. 11. Saved: config file only. 12. Patterns: ABSENT.
13. Columns: `-h` hide or show fields; `-e` "Automatically hide empty fields".
14. Wrap: n/a.
15. Multi-line: `-x never | inline | auto | always` (a useful four-way model for stack traces).
16. Highlighting: colour by level and by field kind; themes.
17–19. Copy, export, permalink: n/a.
20. Keyboard: the pager's.
21. Time zone: "Displays timestamps in UTC by default while allowing effortless timezone switching with the `-Z` option" and `-L` for local.
22. Theme: `--theme`.

#### 3.B.3 stern

Source: https://github.com/stern/stern

1. Free text: `--include, -i` "Log lines to include. (regular expression)".
2. Structured filter: by source only: `--selector`, `--namespace`, `--container`, `--condition`.
3. Include / exclude: `--exclude, -e`; `--exclude-pod`; `--exclude-container`.
4. Facets: ABSENT.
5. Time: `--since` (default 48h), `--tail N`.
6. Histogram: ABSENT.
7. Live tail: the default; `--no-follow`; pause n/a.
8. Whole entry: `--output raw | json | extjson | ppextjson`; `--template`.
9–12. Context, correlation, saved, patterns: ABSENT.
13. Columns: `--only-log-lines`, templates.
14–15. Wrap, multi-line: n/a.
16. Highlighting: `--highlight, -H`; a colour per pod ("Each result is color coded for quicker debugging.").
17–19. n/a.
20. Keyboard: n/a.
21. Time zone: `--timestamps`, `--timezone` (default Local).
22. `--color auto|always|never`.

#### 3.B.4 k9s logs view

Source (the key table in the code): https://raw.githubusercontent.com/derailed/k9s/master/internal/view/log.go

1. Free text: `/` then Enter filters the lines.
2–4. Structured filter, include/exclude from value, facets: ABSENT (inverse filter: UNCONFIRMED).
5. Time presets on digit keys: `0` tail, `1` head, `2` 1m, `3` 5m, `4` 15m, `5` 30m, `6` 1h.
6. Histogram: ABSENT.
7. Live tail: on; `s` "Toggle AutoScroll".
8. Whole entry: ABSENT (plain lines).
9–12. ABSENT. `m` "Mark" draws a marker line (a cheap "where was I").
13. Columns: `t` "Toggle Timestamp"; `a` "Toggle AllContainers".
14. Wrap: `w` "Toggle Wrap".
15. Multi-line: n/a.
16. Highlighting of the filter text: UNCONFIRMED.
17. Copy: `c` "Copy". 18. Export: `Ctrl+S` "Save" to a file. 19. Permalink: n/a.
20. Keyboard: everything is one key; `f` full screen; `Shift+C` clear.
21. Time zone: UNCONFIRMED.
22. Skins.

#### 3.B.5 Loggo, and four small tools with one good idea each

- **Loggo** https://github.com/aurc/loggo : a table of structured entries in the terminal; "Display only log entries that match search/filter criteria"; "Convenient key finder and operators for filter expression crafting"; "Drill down onto each log entry"; "Copy Log-Entry to Clipboard"; column templates ("Fine Tune how columns are displayed"); it "natively supports GCP Logging". Histogram, facets, context, saved queries, patterns: ABSENT in the README.
- **tailspin** https://github.com/bensadeh/tailspin : "No setup or config required"; "Highlights numbers, dates, IP-addresses, UUIDs, URLs and more" inside plain text.
- **klp** https://github.com/dloss/klp : context flags "`-B N`", "`-A N`", "`-C N`: Show N lines before and after match"; "`--mark-gaps` to visually separate events that are far apart in time"; "`--normalize` to replace common patterns (like IP addresses, emails, timestamps) with placeholders"; "`--fuse`" condenses events close in time.
- **fblog** https://github.com/brocode/fblog : "tries to detect the message, severity and timestamp of a log entry."
- **angle-grinder** https://github.com/rcoh/angle-grinder : `parse`, `where`, `count`, `timeslice` in a pipe, "live-updating, in your terminal."

#### 3.B.6 macOS Console.app

Sources: https://support.apple.com/guide/console/find-log-messages-and-activities-cnslbf30b61a/mac , https://support.apple.com/guide/console/customize-the-log-window-cnsl35710/mac , https://support.apple.com/guide/console/keyboard-shortcuts-cnsl99a72ebe/mac

1. Free text: "type a search phrase, then press Return."
2. Structured filter: tokens in the search field with prefixes ("type p:Spotlight"); each token has a menu for the property and for contains / does not contain.
3. Filter from a value: "Control-click a log message or activity." then show or hide by Process, Thread, Type…; the token is added to the search field.
4. Facets with counts: ABSENT.
5. Time range: ABSENT (a date token only). The best-known complaint: "So how to look at an event which happened a couple of minutes ago, or last night?" https://eclecticlight.co/2020/06/14/last-week-on-my-mac-console-the-vital-tool-that-apple-abandoned/
6. Histogram: ABSENT.
7. Live: Start; a Now button ("The log messages automatically scroll to always show the most recent message."); Clear; Reload. A Pause button: UNCONFIRMED in Apple's text.
8. Whole entry: "The log message details appear in the lower half of the window and show the entire message."; Right Arrow expands in line, Left Arrow collapses.
9. Context: ABSENT. 10. Correlation: Activities group messages by the activity that caused them.
11. Saved: "The saved search appears in the Favorites bar." Two exist from the start: "All Messages and Errors and Faults."
12. Patterns: ABSENT.
13. Columns: show, hide, drag to reorder, resize.
14–15. Wrap, multi-line: one line in the table, all in the detail pane.
16. Highlighting: Command-F finds text; UNCONFIRMED whether matches are marked in the table.
17. Copy: Command-C copies the selected messages as plain text ("can only copy entries in unstructured format", Oakley, same URL).
18. Export: ABSENT ("can't save anything to a file").
19. Permalink: ABSENT.
20. Keyboard: "Option-Command-F" search, "Command-F" find, "Command-G" next, "Command-K" clear, "Shift-Command-N" jump to most recent.
21. Time zone: ABSENT.
22. Follows the system dark mode; severity is a coloured dot with no word.

#### 3.B.7 Table inspectors: Proxyman and HTTP Toolkit

Sources: https://proxyman.com/docs/basic-features/content-filter.md , https://proxyman.com/docs/basic-features/request-response-viewer.md , https://proxyman.com/docs/basic-features/copy-as.md , https://httptoolkit.com/docs/reference/view-page/

1. Free text: one bar on Cmd+F. HTTP Toolkit: "You can type text here and it'll be matched directly against the text of every part of every exchange, except the body itself."
2. Structured filter in the same bar: HTTP Toolkit "`status!=200`", "`hostname`"; Proxyman picks field (URL, Status Code, Duration…) and match (Contains, Equal, Regex), up to 10 joined by AND/OR.
3. From a value: UNCONFIRMED. 4. Facets: Proxyman's left tree of apps and hosts (counts UNCONFIRMED).
5–6. Time range, histogram: ABSENT (a capture session).
7. Live: rows arrive; "A button to pause/resume interception."; clear; **pin**: a pinned row "is not deleted when the list is cleared."
8. Whole entry: a detail pane with tabs (Header as key-value table, Query, Body auto-formatted, Raw) and "a native JSON Tree View mode"; HTTP Toolkit: "collapsible sections".
9–10. n/a. 11. Saved filters: Proxyman "Save your current filters as a button on the filter bar"; HTTP Toolkit Pro saves named filter sets.
12. ABSENT. 13. Columns: Proxyman adds columns from any header, query parameter or JSON body value.
14–15. One line per row; body in the pane.
16. Row colour by kind (HTTP Toolkit); manual colour and comment per row (Proxyman).
17. Copy: Copy URL Cmd+C, Copy cURL Shift+Cmd+C; "Supports Markdown Table, CSV, and Raw Request & Response."
18. Export: HAR file of "the currently visible exchanges".
19. Permalink: ABSENT.
20. Keyboard: arrows, Page Up/Down, Home/End move the selection, Shift extends, Cmd+A all, Escape clears; Proxyman has a command palette (Cmd+P).
21–22. System theme; time zone n/a.

Charles: not researched (UNCONFIRMED).

## 4. The best ideas, and the clever ideas users dislike

### 4.1 Fifteen ideas that most reduce steps or teaching

Ordered by how much of the complaint list in section 2 each one removes. "Why" is argued from the evidence in sections 1 and 2; the order itself is judgement.

1. **Click any value to include or exclude it.** Source: Google "Show matching entries" / "Hide matching entries"; Honeycomb "Show only where field is value" / "is not value"; Grafana "Filter for value" / "Filter out value"; Console.app's right-click that adds a token (3.A.3, 3.B.6). Why: the user never has to know the field's path or the NOT syntax, which is the most viewed Stack Overflow question found (2.2 item 11, 63k views) and the "negative filtering is quite useful" habit (E9). Keep Google's two labels.
2. **One box that takes plain words and `field=value`, with suggestions taken from the data.** Source: Google's "Search all fields" turns `hello world` into `SEARCH("hello world")`; Datadog autocomplete and validation messages such as "Missing closing parenthesis character"; Kibana "suggests fields, operators, and values"; Vercel 2026: suggestions from the log data, a pasted request id becomes a filter (3.A.1, 3.A.2). Why: keyword search is the largest single method (E1) and Google's own users asked for it (E6); suggestions teach the language while it is used.
3. **Show the lines around a hit without losing the search.** Source: Datadog "View in context" ("the log lines just before and after, even when they do not match the filter", scoped by host, service, container); Grafana "Show context" with "Open in split view"; Kibana "View surrounding documents"; lnav `:filter-context`; klp `-C N` (3.A.9). Why: job 3; in Google it takes a pin and a second menu, and users describe re-typing time windows as "very frustrating" (2.4 item 27).
4. **A count chart coloured by severity that you can drag to zoom, and click to scroll.** Source: Google's Timeline ("Scroll to time" without a new query, "Zoom to time"); Grafana's log volume graph (drag to zoom, double-click out); Axiom: drag a span, then "Zoom" or "Show events" (3.A.6). Why: answers "when did it start" with no query; the one thing a Google customer praised by name (P7). Drag-to-zoom in Datadog and Kibana is UNCONFIRMED from their docs.
5. **The message first, on one line, with the fields the user chose remembered.** Source: fblog "tries to detect the message, severity and timestamp"; Kibana's "Summary" column replaced when you add fields; Better Stack's message template; Google's summary fields, which can be saved with a query ("Include summary fields") but not as a default (3.A.13). Why: removes the whole of theme 2.3 (items 19 to 23): "the only thing I care about, the error message, is not there".
6. **Open one entry in a side panel; the list does not move.** Source: Datadog side panel; Axiom slide-out with "Navigate up" / "Navigate down"; Honeycomb "Expand in drawer" with `j`/`k`; Kibana flyout with a search over field names and values; Grafana "Inline" or "Sidebar"; Console.app's lower pane (3.A.8). Why: keeps rows a fixed height (5.3), ends the "jumpy" list (2.1 item 5), and arrow keys can walk entries while the panel follows.
7. **Scrolling pauses the live stream; a button returns to now.** Source: Google "Logs continue streaming until you select the scroll bar", then "Restart streaming"; Grafana "Pause" / "Resume"; Vercel "Show New Logs" and "without clearing existing logs"; Console.app "Now" (3.A.7). Why: nothing to learn, and Google users already do it. Add what Sentry does: say why streaming stopped (it switches off at 100 logs per second or after 10 minutes, and says so).
8. **Fields with counts beside the list.** Source: Google's Fields pane ("exact counts of matching log entries", pinned fields); Datadog facets; Kibana "top 10 values"; Grafana Logs Drilldown's chart per label (3.A.4). Why: this is the cheap answer to the GROUP BY question (2.2 item 17) and to "40% use filter, count, sum, trend" (E1); showing the values that exist beats a blank box (Hearst's faceted-search study, numbers UNCONFIRMED).
9. **Fold repeated lines into patterns, and hide a pattern with one click.** Source: Datadog Patterns ("groups them into clusters based on common patterns"); Grafana Drilldown "Include" / "Exclude" on a pattern; Better Stack "Exclude this pattern"; Grafana Explore de-duplication "Exact", "Numbers", "Signature"; Google "Hide similar entries" (3.A.12). Why: noise is a measured cost ("non-fatal errors that will pop up can significantly increase the analysis time", E1) and users ask for it (2.10 item 53). The "Numbers" and "Signature" kinds need no server support.
10. **One click from an entry to everything in the same request or trace.** Source: Google "Show all logs for this trace" and "Correlate by"; Vercel groups all lines per request; Sentry and Axiom link the trace; lnav `o`/`O` jumps along an operation id (3.A.10). Why: correlation is the top pain in the Microsoft survey (E1) and a named job (E9, E12); P8 shows request grouping is loved and item 55 that it is hard to get.
11. **Start without a query: pick a service, see its volume by level.** Source: Grafana Logs Drilldown ("Explore Logs creates a log volume chart for each label"; "You no longer need to be an SRE wizard"), Grafana's stated reason: "Getting developers to learn observability query languages is one of the biggest blockers" (3.A vendor posts). Why: job 1 is "one service, one time"; a first screen that lists the project's resources with error counts makes the first click obvious. It must lead into the normal query, not replace it (see 4.2 item 1).
12. **Recent and saved queries, kept without asking, with two ready-made.** Source: Google keeps recent queries for 30 days; Datadog keeps the 100 most recent searches; Console.app ships "All Messages and Errors and Faults" in a favourites bar; Proxyman saves a filter as a button; Vercel keeps recent queries per project (3.A.11). Why: users say saved queries are what makes Google's tool bearable (P6: "once you've got a few common queries bookmarked, it's not too bad").
13. **A link (and a copy) that carries the query, an absolute time range and the selected entry.** Source: Google's link to a log pins it for the reader, and "Share link" uses an absolute range; Grafana "Copy shortlink" scrolls to the line; Axiom offers "Copy link with relative time" / "with absolute time"; Grafana Drilldown copies "message", "contents as JSON" or "link" (3.A.17, 3.A.19). Why: hand-over ends most sessions (job 5) and people already trade Google query links (P10). For us: accept and produce the console link.
14. **Keys to jump to the next error, and a find-in-results that is the system's own Cmd+F.** Source: lnav `e`/`E`, `w`/`W` ("it's worth it just for the navigation helpers alone"); Axiom and Kibana find in loaded results with Enter / Shift+Enter; Honeycomb `j`/`k`, `u` for UTC, `w` for wrap; k9s digits for time presets (3.B.1, 3.A.20). Why: Google documents no key but Enter, so every key is a gain, and a native app can do what the page cannot; the Ctrl+F complaint in 4.2 item 3 shows the cost of getting it wrong.
15. **Everything as plain text, and download without a small ceiling.** Source: Grafana "Download" as TXT, JSON or CSV; hl and stern print plain lines; Google's own 2022 note: "sometimes all that's needed is the raw text of logs" (E6). Limits elsewhere are low: Google 10,000, Sentry 10,000, Honeycomb 1,000, Datadog 100,000 (3.A.18). Why: theme 2.5, and E10: "see the log from one process, from beginning to end, as a text file". A desktop app can page through the API to a file with a progress bar and a clear end.

Close behind: a pin that survives "clear" (HTTP Toolkit, Google's pin); "time since the selected entry" (Honeycomb "Δ Time", klp); highlighting of ids, addresses and URLs inside plain text (tailspin); "Set in query" shown in the time control when the query holds a time (Axiom), which answers the trap Google documents (2.6 item 39).

### 4.2 Eight ideas that look clever but users dislike

1. **A builder as the main door, with the text hidden or second-class.** "The explore ui for setting labels is atrocious and painful, and I'd rather just give me the text input for LogQL" and, on the queryless Explore Logs, "I have serious doubts this new UI is something I will care about at all." https://news.ycombinator.com/item?id=39980256 . Experienced users want text; beginners want clicks; the two must be the same thing.
2. **A powerful pipe language as the only door.** "LogQL so far just does not click for me… I want to query my logs like a SQL table" https://news.ycombinator.com/item?id=39982094 ; "There's really no point writing complicated queries unless you need to." https://news.ycombinator.com/item?id=39980557 ; Grafana itself: "the last thing you want to do is wrestle with yet another query language." (E7). Someone left Google's tool for this reason (2.2 item 16).
3. **Taking over the find shortcut for the query box.** "Please FFS someone fix the Ctrl+f creating a vscode like find dialog that only finds inside the text input. I never want to do a find specifically isolated to my LogQL" https://news.ycombinator.com/item?id=39980256 . Find must search the results.
4. **Endless scrolling that throws away what was read.** "it drops old records when you scroll, so scrolling up and down by more than 100 lines causes a reload of the logs I was just looking at." https://news.ycombinator.com/item?id=17516497
5. **A summary line built from structured fields in place of the message.** "POST 0 B null ms curl/7.68.0 … which is not really informative and I need to expand each log to see what it is." https://stackoverflow.com/questions/74988202 ; "the only thing I care about, the error message, is not there." https://stackoverflow.com/questions/71386202
6. **Quiet limits: capped downloads, sampling, truncation and an empty list with no reason.** "there is an arbitrary limit to how much I can grab (10k lines IIRC)" https://news.ycombinator.com/item?id=39980389 ; "only exporting 1392 logs. So not able to understand as to why" https://stackoverflow.com/questions/72985622 ; "how am I supposed to debug … if I can't see what's going on in the logs?" (2.3 item 26); the "No data found" cases in 2.7. Datadog's live tail samples "uniformly random" when busy (documented; no user complaint found, UNCONFIRMED as a dislike). The lesson: any limit must be said on screen with the way past it.
7. **Motion and redesign ahead of function.** "they have been redesigning the logs interface with fancy animations. And for the longest time ever they removed features from it like streaming logs." https://news.ycombinator.com/item?id=25360545 ; Elastic about its own table: "confusion is a bug that needs to be fixed." https://www.elastic.co/blog/the-evolution-of-discover-in-kibana
8. **A search-engine view of logs that loses their order.** "what you want to do is see logs in the order they happened, and Kibana isn't close. Querying and viewing logs are just slow and cumbersome relative to less/grep." https://news.ycombinator.com/item?id=39981291 ; "looking through a straw with oven mitts on" https://news.ycombinator.com/item?id=39980389 . Ranked or sampled results, and two pages of the same product showing opposite orders (2.1 item 7), break the reader's sense of time.

Smaller ones with evidence: a second time control that disagrees with the query (2.6 item 39); US date order and AM/PM as the only format (item 37); settings that do not stick between windows (2.3 item 23); colour with no legend ("I didn't understand all the colors", lnav); a toggle that resets another setting (k9s issue title "Toggling log timestamps resets the filter for previous messages", UNCONFIRMED).

## 5. Design guidance, with sources

Quotes in this section came through a page reader that summarises; short ones are reliable, re-open the page before quoting a long one in public.

### 5.1 Density and font

1. Row height: IBM Carbon's data table has five heights, 24, 32, 40, 48 and 64 px, with 14px row text, and says "Extra large row heights are only recommended if your data is expected to have two lines of content in a single row." https://carbondesignsystem.com/components/data-table/style/ Elastic's grid: "By default, all rows get a height of 34 pixels." and "Users will be able to toggle between single rows, a configurable line count, or "auto"." https://eui.elastic.co/docs/components/tabular-content/data-grid/style-and-display **Guidance:** a log list at 24 to 32 px rows with 14px text; two or three named densities; row height as "one line / N lines / all" because that is what Kibana and Google ("To show up to 10 lines for each log entry, select Format and click Wrap lines.") users know.
2. Font size: Apple's macOS default body is 13pt with 16pt line height, minimum 10pt https://developer.apple.com/design/human-interface-guidelines/typography ; Grafana offers "Small font (default), Large font." https://grafana.com/docs/grafana/latest/explore/logs-integration/ **Guidance:** our 14px floor is above the native default; one larger size is enough.
3. Monospace or proportional: **no study was found that compares them for reading log lines: UNCONFIRMED either way.** What sources say: tabular digits are required for columns of numbers (EU Data Visualisation Guide, https://data.europa.eu/apps/data-visualisation-guide/fonts-for-numbers , wording UNCONFIRMED); every tool surveyed in section 3 shows the log message in monospace (terminal tools by nature; Google, Grafana, Datadog, Kibana by choice: observed, not documented, UNCONFIRMED from docs). Messages often carry text that only lines up in monospace: stack traces, indented JSON, padded tables. **Guidance:** interface text, column headers, facets and field names in the app font; the message, raw JSON and query text in monospace; timestamps in tabular digits. This matches the project rule "Code and SQL stay monospaced".

### 5.2 Severity colour

1. The rule: WCAG 2.2, 1.4.1 (Level A): "Color is not used as the only visual means of conveying information, indicating an action, prompting a response, or distinguishing a visual element." https://www.w3.org/WAI/WCAG22/Understanding/use-of-color.html
2. How: Carbon: "status indicators should rely on at least two of the following elements: color, shape, or symbol." and "at least a 3:1 contrast between colors used for status indicators". https://carbondesignsystem.com/patterns/status-indicator-pattern/
3. What people arriving from Google expect: "Blue: Low severities, which are Default, Debug, Info, and Notice." "Yellow: Medium severity, which is Warning." "Red: High severities, which are Error, Critical, Alert, and Emergency." with a different icon per level. https://docs.cloud.google.com/logging/docs/view/logs-explorer-interface
4. Others: Grafana: critical purple, error red, warning yellow, info blue, debug grey https://grafana.com/docs/grafana/latest/explore/logs-integration/ ; Apple Console uses a dot only (red faults, yellow errors, grey debug and info, none for default) https://support.apple.com/guide/console/log-messages-cnsl1012/mac which fails rule 1.
5. Colour-blind safety: red against green is the unsafe pair; the Okabe-Ito set (vermilion, blue, yellow/orange, sky blue, reddish purple) is the usual safe set, adopted by R https://journal.r-project.org/articles/RJ-2023-071/ . Red / yellow / blue, which all three incumbents use, survives the common deficiencies.
6. Bar or coloured text: no source compares them (UNCONFIRMED). All incumbents keep message text neutral and put colour in a small marker.
7. **Guidance:** icon with a distinct shape per level + the word (in the entry view and as a column that can be shown) + colour; blue-family or grey for Default to Notice, yellow for Warning, red for Error and above, and a stronger mark (filled icon or purple, as Grafana) for Critical to Emergency so they are not lost among errors; message text stays neutral; the same colours in the histogram bars, where an error spike must be visible at a glance (the thing trivago praised). Lnav's users complain that they "didn't understand all the colors" https://news.ycombinator.com/item?id=40703892 : never use a colour with no legend or word.

### 5.3 Very long lists (100,000 rows and more)

1. Fixed-height rows are the cheap path: GPUI's `uniform_list` "provides lazy rendering for a set of items that are of uniform height." and "will only render the visible subset of items." https://docs.rs/gpui/latest/gpui/fn.uniform_list.html Variable heights exist (`ListState`, with `ListAlignment::Bottom`: "The list is scrolling from bottom to top, like a chat log.") https://docs.rs/gpui/latest/gpui/struct.ListState.html — whether GPUI Kit 1.1.0 behaves the same must be checked in its source (UNCONFIRMED).
2. Keep the reader's place: "Scroll anchoring attempts to keep the user's view of the document stable across layout changes." https://developer.mozilla.org/en-US/docs/Web/CSS/Guides/Scroll_anchoring ; TanStack: "If someone scrolls up to read history, incoming messages shouldn't yank them back to the bottom." and "Index keys can't make prepend stability work." https://tanstack.com/blog/tanstack-virtual-chat **Guidance:** hold scroll position as (entry id, offset), never as pixels or a row number; identify rows by the entry's `insertId` + timestamp.
3. Never drop what was read: the 2018 complaint "it drops old records when you scroll, so scrolling up and down by more than 100 lines causes a reload of the logs I was just looking at" (2.1, item 1). Keep loaded pages in memory; a native app has no browser height ceiling (browsers stop near 33.5 million px, about 1.4 million rows at 24px: https://meyerweb.com/eric/thoughts/2025/08/07/infinite-pixels/ ).
4. Live tail: all incumbents pause on scroll (Google: "manually scroll to pause the stream."; Grafana: "Click Pause to pause live tailing and explore previous logs without interruptions."). At very high rates Datadog samples and says so: "the Live Tail output is sampled when too many logs matching the query are flowing in." https://docs.datadoghq.com/logs/explorer/live_tail/ **Guidance:** follow only while at the live edge; when paused show "N new entries" and a "Jump to now" button; if entries arrive faster than can be read, say what is being skipped, never skip silently.
5. Expanded rows break uniform height. **Guidance:** keep the list uniform (one line, or a fixed N lines) and show the whole entry in a side or bottom panel, as Datadog, Sentry and Console.app do; this also removes the "jumpy" complaint (2.1, item 5).
6. No engineering write-up on log-list virtualisation from Datadog, Grafana, Sentry or Zed was found (UNCONFIRMED that one exists).

### 5.4 Timestamps

1. Absolute by default: Cloudscape (AWS) recommends relative times in general but absolute when "Users need a specific date and time for when an event occurred or will occur." and "Always include the UTC offset, including for UTC itself." https://cloudscape.design/patterns/general/timestamps/ Logs are that case.
2. Format: ISO order (year-month-day, 24h) offends nobody in the complaints; US order with AM/PM does (2.6, item 37), and one user wants 12-hour (item 38). **Guidance:** default `YYYY-MM-DD HH:mm:ss.SSS` in local time with the zone named once in the column header (for example "Time (UTC+2)"); one switch for UTC; a setting for 12/24-hour following the system setting.
3. Local or UTC: tools split (local by default: Kibana, stern, lnav; UTC by default: hl "Displays timestamps in UTC by default while allowing effortless timezone switching") https://github.com/pamburus/hl . Google's Logs Explorer sets the time zone inside its time-range selector and offers three time formats: "Date, time, and timezone", "Date and time (default)", "Time only" (https://docs.cloud.google.com/logging/docs/view/logs-explorer-interface); its default zone is not stated in the docs (UNCONFIRMED; local time as observed). **Guidance:** local by default for day-one parity; the switch must be one click and visible, and a copied timestamp is always RFC 3339 with offset so it pastes into a query.
4. The useful "relative" time in logs is relative to another line, not to now: klp's "time span between this event and the event before" and `--mark-gaps` https://github.com/dloss/klp ; lnav's elapsed time from a bookmark https://docs.lnav.org/en/latest/hotkeys.html . **Guidance:** offer "time since selected entry" (+1.204 s) and mark long gaps; show "3 min ago" only as a hover or secondary text.
5. Hover-only absolute time is not reachable by keyboard (GitHub's own note on its relative-time element: the title is "inaccessible to screen reader and keyboard users.") https://github.com/github/relative-time-element . Put the full time in the entry panel.
6. The time range trap (2.6, item 39): show one source of truth. If the query text holds a timestamp, show that in the time control as "set by the query" instead of leaving the picker saying something else.

### 5.5 Progressive disclosure for the query language

1. Principle: progressive disclosure "defers advanced or rarely used features to a secondary screen." and "It must be obvious how users progress from the primary to the secondary disclosure levels." https://www.nngroup.com/articles/progressive-disclosure/
2. Two-way sync is the proven pattern, and Google already does it: its menus for resource, log name and severity write into the query and stay in step with it (E6). Grafana: "Each mode is synchronized, so you can switch between them without losing your work, although there are some limitations." with a warning before a lossy switch. https://grafana.com/docs/grafana/latest/datasources/loki/query-editor/
3. Every click writes visible text: GitHub: "The Active filter adds `(category:planned OR category:started)` to your filter." and "GitHub will show available qualifiers, suggest values, and warn when there is a problem with your filter." https://docs.github.com/en/issues/tracking-your-work-with-issues/using-issues/filtering-and-searching-issues-and-pull-requests So using the menus teaches the language.
4. Plain words work at once: Kibana: "To search without naming a field, enter a term." and "As you type in the query bar, Kibana suggests fields, operators, and values." https://www.elastic.co/guide/en/kibana/current/kuery-query.html
5. Click a value instead of typing: Console.app's right-click show/hide that becomes a token; Google's "Show matching entries or Hide matching entries".
6. A warning from users: a builder must never be the only way. "The explore ui for setting labels is atrocious and painful, and I'd rather just give me the text input" https://news.ycombinator.com/item?id=39980256 . And the text must never be hidden so that it surprises: Google's own doc had to explain a time range in the query overriding the picker.
7. **Guidance, as levels:** (a) a search box where plain words just work; (b) chips for resource, severity and time, and include/exclude from any value, each of which appears as query text; (c) the full query text, always one click away, with autocomplete of field names and of values seen in the loaded entries, and errors shown under the exact place; (d) nothing the builder does is impossible to write, and nothing written is thrown away when the builder cannot show it (show it as one "custom" chip).

### 5.6 Designing for people who come from Google's Logs Explorer

1. Principle: "Users will transfer expectations they have built around one familiar product to another that appears similar." https://lawsofux.com/jakobs-law/
2. Same query text: the model is VictoriaMetrics, "MetricsQL is backwards-compatible with PromQL", with the differences listed openly https://docs.victoriametrics.com/victoriametrics/metricsql/ ; Kibana kept Lucene beside KQL. **Guidance:** accept the Logging query language exactly as typed in the console, send it unchanged, and accept a pasted console link (`console.cloud.google.com/logs/query;query=…;timeRange=…`: P10 shows people trade these) as well as offer "Copy console link" so a colleague without the app can open the same view.
3. Same words: keep "Severity", "Resource", "Log name", "Summary fields", "Jump to now", "Stream logs", "Show matching entries", "Hide matching entries", "Pin", "Wrap lines", "Timeline" (Google's name for the histogram), "Saved queries" and "Recent". Source for the terms: https://docs.cloud.google.com/logging/docs/view/logs-explorer-interface
4. Same shortcuts where they exist: editors do this with named presets (VS Code: "Keymap extensions modify the VS Code shortcuts to match those of other editors, so you don't need to learn new keyboard shortcuts." https://code.visualstudio.com/docs/getstarted/keybindings ). Google's docs name only Enter (and the "Run query" button) for running a query; any other shortcut of the page is UNCONFIRMED. Keep Enter; add native ones (Cmd+F find in results, Cmd+K) that the web page could not have.
5. Same behaviour where it is liked: scroll pauses the stream; blue/yellow/red; newest-first or oldest-first as a choice (item 7 in 2.1 shows a user confused by two Google pages disagreeing: pick one default, show the arrow, remember the choice).
6. Say what differs: Figma's importer states what is lost ("Styles are not retained during the import process") https://help.figma.com/hc/en-us/articles/360040514273-Import-files-from-Sketch . **Guidance:** where we differ on purpose (context view, download without the 10,000 limit, summary fields that are remembered), make it an addition, not a rename.

## 6. What could not be confirmed

1. No public usage numbers exist for which log-explorer actions are most used; the job ranking below rank 2 is judgement.
2. Reddit quotes are from an archive copy (pullpush.io); the original pages could not be opened from here.
3. lobste.rs: searched, nothing relevant about Google's Logs Explorer found. Google issue tracker: searched, no public Logs Explorer usability issues found.
4. "Streaming is flaky", "sharing links break" and "JSON expansion is clumsy" (as wording) are not supported by a first-hand recent quote; the nearest evidence is in 2.8, 2.11 P10 and 2.3.
5. Review-site statements (G2, TrustRadius) were seen only in search summaries.
6. Quotes from vendor docs and blogs were relayed by a summarising page reader; long ones may differ by a word from the page.
7. Monospace vs proportional for logs, and colour bar vs coloured text: no comparative source.
8. Items marked UNCONFIRMED inside the capability tables in section 3.
9. A second, wider search of the Reddit archive ended with only five hits; two are used (2.9, items 56 and 57).
