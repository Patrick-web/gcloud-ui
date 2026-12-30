<p align="center">
  <img src="site/img/banner.png" alt="GCloud UI. The everyday parts of Google Cloud, made simple. Screens of the app on a dark background.">
</p>

<p align="center">
  <b>The everyday parts of Google Cloud, made simple.</b><br>
  A fast, native app for Mac, Windows and Linux. Read-only until you switch editing on.
</p>

<p align="center">
  <a href="https://patrick-web.github.io/gcloud-ui/"><b>Website</b></a> &nbsp;|&nbsp;
  <a href="https://github.com/Patrick-web/gcloud-ui/releases/latest"><b>Download</b></a> &nbsp;|&nbsp;
  <a href="#install"><b>How to install</b></a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="site/img/spanner-dark.webp">
  <img src="site/img/spanner-light.webp" alt="GCloud UI showing the rows of a Spanner table beside the list of tables.">
</picture>

<sub>The company, its people and its data are made up.</sub>

> **Alpha.** This is version 0.0.1. Expect rough edges, and please [report them](https://github.com/Patrick-web/gcloud-ui/issues).

## What it does

| Tool | What you can do |
|---|---|
| **Spanner** | Browse tables, follow interleaved rows, run SQL, keep queries, change rows with a review step |
| **Cloud Storage** | Walk through buckets, preview files, upload and download |
| **IAM** | See who has access to what, spot public or outside access, see what changed |
| **Logs** | Search, follow live, narrow by level, source and time |
| **Artifact Registry** | Repositories, packages and versions |
| **Scheduler and Tasks** | Jobs, queues, why the last run failed |

It is written in Rust and draws with [GPUI](https://www.gpui.rs) through [GPUI Kit](https://gpui-kit.com).

<table>
<tr>
<td width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="site/img/storage-dark.webp"><img src="site/img/storage-light.webp" alt="Cloud Storage with a picture previewed."></picture></td>
<td width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="site/img/iam-dark.webp"><img src="site/img/iam-light.webp" alt="The list of who has access to a project."></picture></td>
</tr>
<tr>
<td><picture><source media="(prefers-color-scheme: dark)" srcset="site/img/logging-dark.webp"><img src="site/img/logging-light.webp" alt="Logs with a chart of errors over time."></picture></td>
<td><picture><source media="(prefers-color-scheme: dark)" srcset="site/img/scheduler-dark.webp"><img src="site/img/scheduler-light.webp" alt="A failed scheduled job."></picture></td>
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
| `⌘1` to `⌘6` | Spanner, Storage, IAM, Logs, Registry, Scheduler |
| `⌘F` | Search where you are |
| `⌘R` | Read again |
| `⌘E` | Export the list |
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
