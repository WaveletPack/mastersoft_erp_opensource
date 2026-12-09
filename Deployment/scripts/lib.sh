# Shared helpers for the Deployment scripts. Sourced, never executed.
# shellcheck shell=bash

# Root of the Deployment directory (the file that sourced this lives in scripts/).
deployment_root() {
    cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd
}

# Loads Deployment/.env into the environment (and exports it) and applies the
# documented defaults.
load_env() {
    local root="$1"
    if [ ! -f "$root/.env" ]; then
        echo "Missing $root/.env - copy .env.example to .env and edit it." >&2
        exit 1
    fi
    set -a
    # shellcheck disable=SC1091
    . "$root/.env"
    set +a
    NAMESPACE="${NAMESPACE:-campusrs}"
    OVERLAY="${OVERLAY:-production}"
    IMAGE="${IMAGE:-campusrs:latest}"
}

require_kubectl() {
    if ! command -v kubectl >/dev/null 2>&1; then
        echo "kubectl is required (see ubuntu/02-install-k3s.sh)." >&2
        exit 1
    fi
    kubectl cluster-info >/dev/null 2>&1 || {
        echo "No Kubernetes cluster is reachable from the current context." >&2
        exit 1
    }
}

# Reads KEY from .env, or appends KEY=<generated> and echoes the value.
ensure_secret() {
    local root="$1" key="$2" value
    value="$(grep -E "^${key}=" "$root/.env" 2>/dev/null | tail -n 1 | cut -d= -f2- || true)"
    if [ -z "$value" ]; then
        value="$3"
        printf '\n%s=%s\n' "$key" "$value" >> "$root/.env"
    fi
    printf '%s' "$value"
}
