# CampusRS deployment

Everything needed to run CampusRS on a freshly installed Ubuntu server with
Kubernetes (k3s), including scheduled backups and a tested restore path.

## Layout

```
Deployment/
├── .env.example            # deployment settings (copy to .env)
├── ubuntu/                 # one-time server preparation
│   ├── 01-bootstrap.sh     # packages, Docker, firewall, NTP
│   ├── 02-install-k3s.sh   # single-node Kubernetes + kubectl + ingress + storage
│   └── 03-build-image.sh   # build the app image and import/push it
├── k8s/
│   ├── base/               # app, config, uploads/backups volumes, backup CronJob
│   ├── components/
│   │   └── postgres/       # optional in-cluster database
│   └── overlays/
│       ├── production/     # base + Postgres (default)
│       ├── external-db/    # base only, for a managed database
│       └── local/          # production exposed on NodePort :30080
└── scripts/
    ├── lib.sh              # shared helpers
    ├── deploy.sh           # deploy / upgrade (with pre-upgrade backup)
    ├── status.sh           # workloads, storage and recent backups
    ├── backup-now.sh       # on-demand backup
    ├── restore.sh          # restore a dump + uploads archive
    └── uninstall.sh        # remove workloads (or --purge everything)
```

## Quick start (fresh Ubuntu 22.04/24.04)

```bash
cd Deployment
cp .env.example .env && chmod 600 .env   # set DOMAIN (and optionally more)

sudo ./ubuntu/01-bootstrap.sh
sudo ./ubuntu/02-install-k3s.sh

./ubuntu/03-build-image.sh              # builds campusrs:latest
./scripts/deploy.sh
./scripts/status.sh
```

The app is then served at `http://<DOMAIN>` (or `<node-ip>:30080` with
`OVERLAY=local`). For HTTPS, point a DNS record at the server and set
`TLS_SECRET`/`CERT_MANAGER_ISSUER` once cert-manager is installed, or terminate
TLS at your own proxy.

With an existing cluster, skip the two `ubuntu/0[12]` scripts, export
`KUBECONFIG`, push the image to a registry (`REGISTRY=... ./ubuntu/03-build-image.sh`)
and set `IMAGE` in `.env`.

## Modular structure

The Rust backend is already split by responsibility, and the deployment
mirrors that split instead of treating the app as one monolith:

| Backend crate | What it owns | Deployment component |
| --- | --- | --- |
| `crates/domain` | Pure business rules | Compiled into the app |
| `crates/db` | SQL, migrations, repositories | Migrations run on app start; `components/postgres` provides the database |
| `crates/api` | Server functions, auth, jobs, storage | `base` app Deployment |
| `crates/ui`, `crates/app` | Design system and screens (SSR + wasm) | `base` app Deployment and Service |
| `crates/web` | Router, health/metrics, static serving | `base` app Deployment |

Optional pieces are separate kustomize components/overlays, so a deployment
can include only what it needs:

- **In-cluster Postgres** (`components/postgres`) or a managed database
  (`OVERLAY=external-db` + `EXTERNAL_DATABASE_URL`).
- **Local uploads volume** by default, or **S3-compatible storage**
  (RustFS/MinIO) by setting `CAMPUS_S3_*` in `.env`.
- **ERP Office** document editing when `ERP_OFFICE_URL`/`ERP_OFFICE_JWT_SECRET`
  are configured.
- **NodePort** exposure (`OVERLAY=local`) for single-box installs.

## Configuration

`Deployment/.env` drives the scripts; `.env.example` documents every setting.
Secrets are generated once by `deploy.sh` and appended to `.env` (mode 600).
They are then stored in the `campusrs-secrets` Kubernetes Secret (never in
git). Non-secret settings live in the `campusrs-config` ConfigMap.

## Backups

The `campusrs-backup` CronJob runs daily at 02:00 (Asia/Kolkata, `RETENTION_DAYS=14`):

1. `pg_dump` in custom format, verified with `pg_restore -l`.
2. `tar.gz` of the uploads volume.
3. SHA-256 checksums of both.
4. Old files pruned.

Backups live on the `campusrs-backups` PVC (mounted read-only at `/backups`
in the app pod for listing). `deploy.sh` also takes a backup before every
upgrade.

```bash
./scripts/backup-now.sh --wait          # on demand
./scripts/status.sh                    # list what exists
./scripts/restore.sh db-20261209-020000.dump
```

Restore scales the app down, restores the database and uploads in a Job, and
scales the app back up. For off-site copies, copy the backup volume (or set
`CAMPUS_S3_*` so uploads already live in object storage) and follow the
Postgres backup notes in `docs/RUNBOOK.md`.

## Operational notes

- Target topology: one Ubuntu server (single-node k3s). The uploads and
  backup volumes are `ReadWriteOnce`; for multi-node clusters use a
  `ReadWriteMany` storage class or object storage for uploads.
- The backup Job mounts the uploads volume read-only next to the app. On a
  single node that is safe; on multi-node clusters the Job may need to be
  scheduled on the same node as the app.
- `docs/RUNBOOK.md` covers health, logs, key rotation and common issues.
