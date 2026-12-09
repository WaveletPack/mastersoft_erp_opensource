#!/usr/bin/env bash
# Deploys or upgrades CampusRS on the current kubectl context.
#
#   ./scripts/deploy.sh
#
# Reads Deployment/.env, generates missing secrets on first run, takes a
# pre-upgrade backup when a release already exists, applies the kustomize
# overlay and waits for the rollout.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
# shellcheck disable=SC1091
. "$root/scripts/lib.sh"
load_env "$root"
require_kubectl

if [ -z "${DOMAIN:-}" ] || [ "$DOMAIN" = "campus.example.edu" ]; then
    echo "Set DOMAIN in Deployment/.env first." >&2
    exit 1
fi

# One-time secrets, kept in .env (mode 600) so redeploys reuse them.
POSTGRES_PASSWORD="$(ensure_secret "$root" POSTGRES_PASSWORD "$(openssl rand -hex 24)")"
CAMPUS_ENCRYPTION_KEY="$(ensure_secret "$root" CAMPUS_ENCRYPTION_KEY "$(openssl rand -base64 32)")"
chmod 600 "$root/.env"

# The office server calls back to this URL; default it to the ingress host.
if [ -n "${ERP_OFFICE_URL:-}" ] && [ -z "${CAMPUS_PUBLIC_URL:-}" ]; then
    CAMPUS_PUBLIC_URL="http${TLS_SECRET:+s}://$DOMAIN"
fi

if [ -n "${EXTERNAL_DATABASE_URL:-}" ]; then
    DATABASE_URL="$EXTERNAL_DATABASE_URL"
    if [ "$OVERLAY" = "production" ]; then
        OVERLAY="external-db"
    fi
else
    DATABASE_URL="postgres://campus:${POSTGRES_PASSWORD}@campusrs-postgres:5432/campus"
fi

echo "Deploying overlay '$OVERLAY' to namespace '$NAMESPACE'"

# The namespace must exist before the Secret.
kubectl create namespace "$NAMESPACE" --dry-run=client -o yaml | kubectl apply -f -

secret_args=(
    --from-literal=DATABASE_URL="$DATABASE_URL"
    --from-literal=CAMPUS_ENCRYPTION_KEY="$CAMPUS_ENCRYPTION_KEY"
    --from-literal=POSTGRES_USER=campus
    --from-literal=POSTGRES_PASSWORD="$POSTGRES_PASSWORD"
    --from-literal=POSTGRES_DB=campus
)
for key in VAPID_PRIVATE_KEY VAPID_PUBLIC_KEY VAPID_SUBJECT \
    ERP_OFFICE_URL ERP_OFFICE_JWT_SECRET CAMPUS_PUBLIC_URL \
    CAMPUS_S3_ENDPOINT CAMPUS_S3_ACCESS_KEY CAMPUS_S3_SECRET_KEY \
    CAMPUS_S3_BUCKET CAMPUS_S3_REGION; do
    value="${!key:-}"
    if [ -n "$value" ]; then
        secret_args+=(--from-literal="$key=$value")
    fi
done
kubectl -n "$NAMESPACE" create secret generic campusrs-secrets \
    "${secret_args[@]}" --dry-run=client -o yaml | kubectl apply -f -

# Back up the running release before changing it (the first install has no
# CronJob yet). SKIP_BACKUP=1 overrides.
if [ "${SKIP_BACKUP:-0}" != "1" ] \
    && kubectl -n "$NAMESPACE" get cronjob campusrs-backup >/dev/null 2>&1; then
    echo "Taking a pre-upgrade backup"
    if ! "$root/scripts/backup-now.sh" --wait; then
        echo "Pre-upgrade backup failed; aborting. Set SKIP_BACKUP=1 to override." >&2
        exit 1
    fi
fi

kubectl apply -k "k8s/overlays/$OVERLAY"
if [ "$IMAGE" != "campusrs:latest" ] || [ -n "${REGISTRY:-}" ]; then
    kubectl -n "$NAMESPACE" set image deployment/campusrs app="$IMAGE"
fi
kubectl -n "$NAMESPACE" rollout status deployment/campusrs --timeout="${ROLLOUT_TIMEOUT:-300s}"

# Ingress (skipped for the NodePort overlay).
if [ "${CREATE_INGRESS:-1}" = "1" ] && [ "$OVERLAY" != "local" ]; then
    tls_block=""
    if [ -n "${TLS_SECRET:-}" ]; then
        tls_block="  tls:
    - hosts: [\"$DOMAIN\"]
      secretName: $TLS_SECRET"
    fi
    annotations=""
    if [ -n "${CERT_MANAGER_ISSUER:-}" ]; then
        annotations="  annotations:
    cert-manager.io/cluster-issuer: \"$CERT_MANAGER_ISSUER\""
    fi
    kubectl apply -f - <<EOF
apiVersion: networking.k8s.io/v1
kind: Ingress
metadata:
  name: campusrs
  namespace: $NAMESPACE
$annotations
spec:
  ingressClassName: ${INGRESS_CLASS:-traefik}
  rules:
    - host: $DOMAIN
      http:
        paths:
          - path: /
            pathType: Prefix
            backend:
              service:
                name: campusrs
                port:
                  number: 80
$tls_block
EOF
    echo "Ingress: http${TLS_SECRET:+s}://$DOMAIN"
else
    echo "App: http://<node-ip>:30080"
fi

echo "Done. Check with ./scripts/status.sh"
