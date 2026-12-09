#!/usr/bin/env bash
# Removes the CampusRS workloads. Persistent data is kept unless --purge is
# given (which then asks for confirmation).
#
#   ./scripts/uninstall.sh
#   ./scripts/uninstall.sh --purge
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck disable=SC1091
. "$root/scripts/lib.sh"
load_env "$root"
require_kubectl

kubectl delete -k "k8s/overlays/$OVERLAY" --ignore-not-found
kubectl -n "$NAMESPACE" delete ingress campusrs --ignore-not-found

if [ "${1:-}" = "--purge" ]; then
    echo "This deletes the database, uploads and backups of '$NAMESPACE' forever."
    read -r -p "Type 'purge' to continue: " answer
    if [ "$answer" != "purge" ]; then
        echo "Aborted; workloads are already removed but data is kept."
        exit 1
    fi
    kubectl -n "$NAMESPACE" delete pvc --all --ignore-not-found
    kubectl delete namespace "$NAMESPACE" --ignore-not-found
fi
echo "Uninstalled."
