#!/usr/bin/env bash
# Shows the CampusRS workloads, storage and recent backups.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck disable=SC1091
. "$root/scripts/lib.sh"
load_env "$root"
require_kubectl

kubectl -n "$NAMESPACE" get pods,svc,ingress,pvc,cronjob

echo
echo "Recent backups:"
kubectl -n "$NAMESPACE" exec deploy/campusrs -- \
    sh -c 'ls -lh /backups 2>/dev/null | tail -n 8' || echo "  (none yet)"

echo
echo "Recent jobs:"
kubectl -n "$NAMESPACE" get jobs --sort-by=.metadata.creationTimestamp 2>/dev/null | tail -n 6
