#!/usr/bin/env bash
# Builds the CampusRS server image and makes it available to the cluster.
#
#   ./ubuntu/03-build-image.sh
#
# For a single-node k3s the image is imported into containerd. With REGISTRY
# set it is tagged and pushed instead (for a remote or multi-node cluster).
set -euo pipefail

repo_root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$repo_root"

IMAGE="${IMAGE:-campusrs:latest}"

echo "Building $IMAGE"
docker build -t "$IMAGE" .

if [ -n "${REGISTRY:-}" ]; then
    remote="${REGISTRY%/}/$IMAGE"
    docker tag "$IMAGE" "$remote"
    docker push "$remote"
    echo "Pushed $remote - set IMAGE=$remote in Deployment/.env"
elif command -v k3s >/dev/null 2>&1; then
    echo "Importing $IMAGE into k3s containerd"
    docker save "$IMAGE" | k3s ctr images import -
else
    echo "No k3s on this host and no REGISTRY set; the image exists only in Docker." >&2
fi
