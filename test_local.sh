#!/usr/bin/env bash
set -euo pipefail

PORT="${1:-8099}"
KEY="${2:-acc-local-key}"
BASE="http://localhost:${PORT}"

echo "Status:"
curl "${BASE}/system/status" -H "Authorization: Bearer ${KEY}"
echo

echo "Comandi ed endpoint:"
curl "${BASE}/commands" -H "Authorization: Bearer ${KEY}"
echo

echo "Screen info:"
curl "${BASE}/screen/info" -H "Authorization: Bearer ${KEY}"
echo

echo "Scarico screenshot in screen.png"
curl "${BASE}/screen/view" -H "Authorization: Bearer ${KEY}" --output screen.png
open screen.png 2>/dev/null || true
