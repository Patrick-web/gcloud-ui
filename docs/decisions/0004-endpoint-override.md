# 4. The test endpoint accepts loopback addresses only

**Decision.** `GCLOUD_UI_ENDPOINT` sends every Google API call to one base address, as `{base}/{google host}/{path}`. The app refuses to start if the address is not a loopback address. With it set, the app uses a made-up token and does not run gcloud, unless `GCLOUD_UI_GCLOUD` names the binary to run.

**Why.** Development and tests must never touch real projects, and an override that accepted any address would be a way to collect real tokens.
