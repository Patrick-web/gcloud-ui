# Licences and notices

GCloud UI is free software under the [MIT licence](../LICENSE).

GCloud UI is not made by, endorsed by or connected with Google. "Google", "Google Cloud" and the names of its services are trademarks of Google LLC.

## What comes with the app

| Part | Licence |
|---|---|
| Google Sans Flex, the font | [SIL Open Font License 1.1](../crates/app/assets/fonts/OFL.txt), with its [trademark notes](../crates/app/assets/fonts/TRADEMARKS.md) |
| Phosphor Icons | MIT |
| Lucide icons (part of the toolkit) | ISC |
| GPUI Kit and GPUI | Apache 2.0 |
| SQLite (for the sample data) | Public domain |
| Rust libraries | Their own licences, mostly MIT and Apache 2.0. Each release download holds the full texts in `THIRD-PARTY.txt`. |

## Privacy

- The app talks to Google Cloud with the login of your `gcloud` command line, and to GitHub to look for new versions. It talks to nothing else.
- There is no tracking and no usage data.
- Settings and query history stay on your computer. Query results, tokens and secret values are never saved.
- A crash leaves a short note on your computer: the version, the system and the place in the code. It is sent nowhere. "Report a problem" shows you everything before you post it.
