#!/usr/bin/env bash
# Installs a single-node k3s cluster (Kubernetes + Traefik ingress + local-path
# storage) and makes kubectl usable for the invoking user. Skip this script if
# you already have a cluster and KUBECONFIG.
set -euo pipefail

if [ "$(id -u)" -ne 0 ]; then
    echo "Run as root: sudo $0" >&2
    exit 1
fi

if command -v k3s >/dev/null 2>&1; then
    echo "k3s is already installed."
else
    curl -sfL https://get.k3s.io | INSTALL_K3S_EXEC="--write-kubeconfig-mode 640" sh -
fi

export KUBECONFIG=/etc/rancher/k3s/k3s.yaml
for _ in $(seq 1 60); do
    if kubectl get nodes >/dev/null 2>&1; then
        break
    fi
    sleep 5
done
kubectl get nodes
kubectl get storageclass

# Let the login user (not root) run kubectl.
target_user="${SUDO_USER:-root}"
if [ "$target_user" != "root" ] && [ -d "/home/$target_user" ]; then
    install -d -m 700 -o "$target_user" -g "$target_user" "/home/$target_user/.kube"
    cp /etc/rancher/k3s/k3s.yaml "/home/$target_user/.kube/config"
    chown "$target_user:$target_user" "/home/$target_user/.kube/config"
    chmod 600 "/home/$target_user/.kube/config"
    echo "kubectl configured for $target_user (~/.kube/config)."
fi

echo "Cluster ready. Next: ./ubuntu/03-build-image.sh"
