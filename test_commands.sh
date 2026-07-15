#!/usr/bin/env bash
set -euo pipefail

PORT="${1:-8099}"
KEY="${2:-acc-local-key}"
BASE="http://localhost:${PORT}"
ROOT="$(cd "$(dirname "$0")" && pwd)"

curl -X POST "${BASE}/commands/preview" \
  -H "Authorization: Bearer ${KEY}" \
  -H "Content-Type: application/json" \
  --data-binary "@${ROOT}/examples/random_length.json"

echo

echo "--- C++ interno ---"
curl -X POST "${BASE}/commands/preview" \
  -H "Authorization: Bearer ${KEY}" \
  -H "Content-Type: application/json" \
  --data-binary "@${ROOT}/examples/cpp_payload.json"

echo
