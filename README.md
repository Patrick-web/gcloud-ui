<p align="center">
  <img src="site/img/banner.png" alt="GCloud UI. The everyday parts of Google Cloud, made simple. Screens of the app on a dark background.">
</p>

> **Alpha.** This is version 0.0.1. Expect rough edges, and please [report them](https://github.com/Patrick-web/gcloud-ui/issues).

## What it does

| Tool | What you can do | Changes |
|---|---|---|
| **Spanner** | Browse tables, follow interleaved rows, run SQL, keep queries | Rows and schema, with a review step |
| **Cloud Storage** | Walk through buckets, preview files, download | Upload, copy, edit and delete files |
| **IAM** | See who has access to what, spot public or outside access, see what changed | Only reads |
| **Logs** | Search, follow live, narrow by level, source and time | Only reads |
| **Artifact Registry** | Repositories, packages, versions and the command to pull them | Only reads |
| **Scheduler and Tasks** | Jobs, queues, why the last run failed | Run a job or a task now, pause and resume |
| **Secret Manager** | Find a secret, reveal one value for a short time, see who can read it | Add, switch off, switch on and destroy versions |
| **Cloud Run** | Services and jobs, what is broken, which revision gets the visitors, what differs between two | Only reads |
| **Pub/Sub** | Which subscriptions fall behind, who listens to a topic, a look at waiting messages | Publish one message, send failed ones again |
| **BigQuery** | Find a table, see its first rows, run `SELECT` queries, know how much they read first | Only reads |

Changes need editing switched on for the project, and everything starts read-only. In Pub/Sub, looking at messages counts as a delivery to the real reader; the app says so first.

The app was built against a stand-in for Google Cloud. Cloud Run, Pub/Sub and BigQuery have not been tried against the real Google Cloud yet.

It is written in Rust and draws with [GPUI](https://www.gpui.rs) through [GPUI Kit](https://gpui-kit.com).

<table>
<tr>
<td width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="site/img/spanner-dark.webp"><img src="site/img/spanner-light.webp" alt="The rows of a table beside the list of tables."></picture></td>
<td width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="site/img/storage-dark.webp"><img src="site/img/storage-light.webp" alt="Cloud Storage with a picture previewed."></picture></td>
</tr>
<tr>
<td width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="site/img/iam-dark.webp"><img src="site/img/iam-light.webp" alt="The list of who has access to a project."></picture></td>
<td width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="site/img/logging-dark.webp"><img src="site/img/logging-light.webp" alt="Logs with a chart of errors over time."></picture></td>
</tr>
<tr>
<td width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="site/img/registry-dark.webp"><img src="site/img/registry-light.webp" alt="The versions of a container image and its pull command."></picture></td>
<td width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="site/img/scheduler-dark.webp"><img src="site/img/scheduler-light.webp" alt="A failed scheduled job."></picture></td>
</tr>
<tr>
<td width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="site/img/secrets-dark.webp"><img src="site/img/secrets-light.webp" alt="The versions of a secret."></picture></td>
<td width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="site/img/run-dark.webp"><img src="site/img/run-light.webp" alt="Cloud Run services, the failed one first."></picture></td>
</tr>
<tr>
<td width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="site/img/pubsub-dark.webp"><img src="site/img/pubsub-light.webp" alt="Subscriptions, the furthest behind first."></picture></td>
<td width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="site/img/bigquery-dark.webp"><img src="site/img/bigquery-light.webp" alt="A query and its rows."></picture></td>
</tr>
</table>

## Install

1. Install the [Google Cloud CLI](https://cloud.google.com/sdk/docs/install) and run `gcloud auth login`. To look around first, skip this and choose **Try with sample data** in the app.
2. Download the file for your computer from the [latest release](https://github.com/Patrick-web/gcloud-ui/releases/latest).

   | Computer | File ends in | Then |
   |---|---|---|
   | Mac with an Apple chip | `macos-arm64.dmg` | Drag GCloud UI to Applications |
   | Mac with an Intel chip | `macos-x86_64.dmg` | Drag GCloud UI to Applications |
   | Windows | `windows-x86_64.zip` | Unpack it and open `GCloud UI.exe` |
   | Linux | `linux-x86_64.AppImage` | `chmod +x` the file, then open it |
   | Linux, unpacked | `linux-x86_64.tar.gz` | Unpack it and run `./gcloud-ui` |

The Mac app needs macOS 13 or later. The Windows app isn't signed yet: if Windows stops it, choose **More info**, then **Run anyway**. Linux needs Vulkan. Windows and Linux have had much less use than the Mac.

The app looks for new versions, downloads and installs them by itself, and starts the new one when you restart it. You can change that in Settings, under Updates.

## Keyboard

As on a Mac:

| Key | What it does |
|---|---|
| `⌘K` | Find anything |
| `⌘1` to `⌘9` | Spanner, Storage, IAM, Logs, Registry, Scheduler, Secrets, Cloud Run, Pub/Sub |
| `⌘F` | Search where you are |
| `⌘R` | Read again |
| `⌘E` | Export the list |
| `⇧⌘E` | Switch editing on or off |
| `⌘,` | Settings |

## Your data

- The app uses the login of your `gcloud` command line. It talks to Google Cloud, and to GitHub to look for new versions.
- No tracking, no usage data.
- Tokens, query results and secret values are never saved.

More in [notices and privacy](docs/NOTICES.md).

## Build it yourself

You need [Rust](https://rustup.rs); `rust-toolchain.toml` picks the version. On Linux, install the packages listed in [`release.yml`](.github/workflows/release.yml) first.

```sh
cargo run --release -p gcloud-ui
```

`zsh scripts/test.sh` runs the app tests against a stand-in for Google Cloud that is part of the repository; no account is needed.

| Folder | What is in it |
|---|---|
| `crates/app` | The app |
| `crates/core` | Logic without a screen or a network |
| `crates/gcp` | Talking to Google Cloud |
| `crates/fakecloud` | The stand-in, also behind the sample data |
| `site` | The website |

The [design rules](docs/DESIGN.md) and [release steps](docs/releasing.md) are written down too.

---

GCloud UI is an independent project. It is not affiliated with, sponsored by or endorsed by Google. [MIT licence](LICENSE).
