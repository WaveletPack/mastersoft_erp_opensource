#!/usr/bin/env bash
# Restores a database dump and its matching uploads archive from the backup
# volume. The app is scaled down while the restore job runs.
#
#   ./scripts/restore.sh db-20261209-020000.dump
#
# Get the dump names from ./scripts/status.sh.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck disable=SC1091
. "$root/scripts/lib.sh"
load_env "$root"
require_kubectl

dump="${1:-}"
if [ -z "$dump" ]; then
    echo "Usage: $0 <db-YYYYmmdd-HHMMSS.dump>" >&2
    echo "Available backups:" >&2
    kubectl -n "$NAMESPACE" exec deploy/campusrs -- \
        sh -c 'ls -1 /backups | grep "^db-.*\.dump$" | sort | tail -n 10' >&2 || true
    exit 1
fi

uploads="uploads-${dump#db-}"
uploads="${uploads%.dump}.tgz"

echo "This REPLACES the database and uploads of namespace '$NAMESPACE' with:"
echo "  $dump"
echo "  $uploads (when it exists)"
read -r -p "Type 'restore' to continue: " answer
if [ "$answer" != "restore" ]; then
    echo "Aborted."
    exit 1
fi

kubectl -n "$NAMESPACE" scale deployment/campusrs --replicas=0
kubectl -n "$NAMESPACE" wait --for=delete pod \
    -l app.kubernetes.io/name=campusrs --timeout=120s || true

kubectl -n "$NAMESPACE" delete job campusrs-restore --ignore-not-found
sed -e "s|__DUMP__|$dump|" -e "s|__UPLOADS__|$uploads|" \
    "$root/k8s/base/restore-job.yaml" | kubectl apply -f -

if ! kubectl -n "$NAMESPACE" wait --for=condition=complete \
    job/campusrs-restore --timeout=900s; then
    kubectl -n "$NAMESPACE" logs job/campusrs-restore || true
    echo "Restore FAILED; the app stays scaled down." >&2
    exit 1
fi
kubectl -n "$NAMESPACE" logs job/campusrs-restore | tail -n 10
kubectl -n "$NAMESPACE" delete job campusrs-restore

kubectl -n "$NAMESPACE" scale deployment/campusrs --replicas=1
kubectl -n "$NAMESPACE" rollout status deployment/campusrs --timeout=300s
echo "Restore complete."
