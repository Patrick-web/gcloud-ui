# 2. fakecloud answers Spanner SQL with SQLite, and the Spanner emulator checks it

**Decision.** `fakecloud` stores each seeded Spanner database in a temporary SQLite file, rewrites the few GoogleSQL spellings that differ, and reports Spanner types from the seeded schema. Transactions are real SQLite transactions on their own connection.

**Why.** The app sends arbitrary SQL. Canned answers would prove that the app can show canned answers. With a real engine, filters, key paging, transactions and row counts are really exercised, and faults, 100,000 rows and permission errors can be added, which the official emulator cannot do.

**Limit.** SQLite is not Spanner. SQL that the app itself generates is also run against the official Spanner emulator by `scripts/emulator-test.sh`. Anything neither can prove is listed in `docs/VERIFY_WITH_REAL_GCP.md`.

**Cost of changing.** Contained in `fakecloud`. Low.
