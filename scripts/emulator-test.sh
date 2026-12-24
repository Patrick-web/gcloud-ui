#!/bin/bash
# Runs the Spanner client against Google's emulator, in a container of its own that is removed afterwards.
# It uses its own name and ports, so an emulator of another project is left alone.
set -euo pipefail
cd "$(dirname "$0")/.."
answer=$(mktemp)
name=gcloud-ui-emulator-test-$$
port=${1:-19020}
trap 'docker rm -f "$name" >/dev/null 2>&1 || true; rm -f "$answer"' EXIT
docker run -d --rm --name $name -p 127.0.0.1:$port:9020 gcr.io/cloud-spanner-emulator/emulator >/dev/null
url=http://127.0.0.1:$port
for i in {1..50}; do curl -fs $url/v1/projects/test-project/instances >/dev/null 2>&1 && break; sleep 0.2; done
post() { curl -sS --fail-with-body -X POST -H 'Content-Type: application/json' -d @- $url/v1/projects/test-project/$1 >"$answer" || { cat "$answer"; return 1; }; }
post instances <<<'{"instanceId":"local","instance":{"config":"emulator-config","displayName":"Local","nodeCount":1}}'
python3 -c '
import json
print(json.dumps({"createStatement": "CREATE DATABASE shop", "extraStatements": [
"""CREATE TABLE Orders (Region STRING(20), Id INT64 NOT NULL, Name STRING(80) NOT NULL, Note STRING(MAX),
   Total NUMERIC, Tags ARRAY<STRING(MAX)>, Info JSON, `At` TIMESTAMP,
   Upper STRING(80) AS (UPPER(Name)) STORED) PRIMARY KEY (Region, Id DESC)""",
"""CREATE TABLE Lines (Region STRING(20), Id INT64 NOT NULL, Line INT64 NOT NULL) PRIMARY KEY (Region, Id DESC, Line),
   INTERLEAVE IN PARENT Orders ON DELETE CASCADE""",
"CREATE INDEX OrdersByName ON Orders(Name)"]}))' | post instances/local/databases
GCLOUD_UI_SPANNER_EMULATOR=$url cargo test -p cloud-gcp --test emulator -- --ignored
