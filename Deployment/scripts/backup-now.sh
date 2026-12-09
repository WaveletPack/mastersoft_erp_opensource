#!/usr/bin/env bash
# Starts an on-demand backup (a Job created from the backup CronJob).
#
#   ./scripts/backup-now.sh          start and return
#   ./scripts/backup-now.sh --wait   start, wait for completion and show the log
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck disable=SC1091
. "$root/scripts/lib.sh"
load_env "$root"
require_kubectl

name="campusrs-backup-manual-$(date +%s)"
kubectl -n "$NAMESPACE" create job --from=cronjob/campusrs-backup "$name"
echo "Started $name"

if [ "${1:-}" = "--wait" ]; then
    if kubectl -n "$NAMESPACE" wait --for=condition=complete "job/$name" --timeout=900s; then
        kubectl -n "$NAMESPACE" logs "job/$name" --tail=20
    else
        kubectl -n "$NAMESPACE" logs "job/$name" --tail=40 || true
        exit 1
    fi
fi
