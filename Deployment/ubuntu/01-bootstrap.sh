#!/usr/bin/env bash
# Prepares a freshly installed Ubuntu 22.04/24.04 server: packages, Docker
# (for building images) and a minimal firewall. Run as root.
set -euo pipefail

if [ "$(id -u)" -ne 0 ]; then
    echo "Run as root: sudo $0" >&2
    exit 1
fi

export DEBIAN_FRONTEND=noninteractive
apt-get update
apt-get install -y --no-install-recommends \
    ca-certificates curl jq openssl git make \
    docker.io

systemctl enable --now docker

# Correct time keeps TLS, sessions and backup timestamps sane.
timedatectl set-ntp true || true

# SSH, HTTP/S and the Kubernetes API. Adjust if you use another port.
if command -v ufw >/dev/null 2>&1; then
    ufw allow 22/tcp
    ufw allow 80/tcp
    ufw allow 443/tcp
    ufw allow 6443/tcp
    ufw --force enable
fi

echo "Bootstrap complete. Next: sudo ./ubuntu/02-install-k3s.sh"
