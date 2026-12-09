# Runbook

## Environment

| Variable | Required | Default | Notes |
| --- | --- | --- | --- |
| `DATABASE_URL` | yes | – | `postgres://campus:campus@127.0.0.1:5433/campus` |
| `CAMPUS_ENV` | no | development | `production` enables secure defaults |
| `CAMPUS_ENCRYPTION_KEY` | in production | dev key | base64 of 32 random bytes |
| `CAMPUS_COOKIE_SECURE` | no | prod: true | `true` behind HTTPS |
| `CAMPUS_SESSION_HOURS` | no | 12 | Session lifetime |
| `CAMPUS_REMEMBER_DAYS` | no | 30 | Remember-me lifetime |
| `CAMPUS_MAX_LOGIN_ATTEMPTS` | no | 8 | Per window |
| `CAMPUS_SEED_DEMO` | no | dev: true | Seeds the demo institution when absent |
| `CAMPUS_ALLOWED_ORIGIN` | no | – | Extra allowed origin for cookie calls |
| `IP` / `PORT` | no | 127.0.0.1:8080 | Listen address |
| `CAMPUS_UPLOAD_DIR` | no | `data/uploads` | Local object storage root |
| `CAMPUS_S3_ENDPOINT` | no | – | Set to use RustFS/MinIO instead of local disk (e.g. `http://127.0.0.1:9000`) |
| `CAMPUS_S3_BUCKET` | no | `campusrs` | Bucket for stored objects |
| `CAMPUS_S3_REGION` | no | `us-east-1` | Signing region |
| `CAMPUS_S3_ACCESS_KEY` / `CAMPUS_S3_SECRET_KEY` | with S3 | – | Credentials for the object store |
| `ERP_OFFICE_URL` | for the embedded editor | – | ERP Office document server base URL, e.g. `http://127.0.0.1:8081` |
| `ERP_OFFICE_JWT_SECRET` | with ERP Office | – | Must match the document server's `JWT_SECRET` |
| `CAMPUS_PUBLIC_URL` | with ERP Office | `http://127.0.0.1:8080` | How the office server reaches this ERP (for file feed and callback) |
| `VAPID_PRIVATE_KEY` | for web push | dev: generated | base64url P-256 scalar |
| `VAPID_PUBLIC_KEY` | for web push | dev: generated | base64url uncompressed point |
| `VAPID_SUBJECT` | no | `mailto:admin@campusrs.local` | Contact for the push service |

Generate a key: `head -c 32 /dev/urandom | base64`.

Without VAPID keys the server generates ephemeral development keys at startup
(logged as a warning). Browser subscriptions made against them stop working
after a restart, so set persistent keys in any shared environment. The
`notifications` job worker encrypts payloads per RFC 8291 and posts them to the
browser's push service; tokens that are not web-push subscriptions are logged
by the development provider instead.

### ERP Office (embedded document editor)

Question papers are edited in an embedded office document server. Without
`ERP_OFFICE_URL` the integration hides itself and papers are downloaded and
re-uploaded by hand. To enable it, deploy the server (the ElixirOffice server
image is ONLYOFFICE-compatible), set `JWT_SECRET` on it, then set
`ERP_OFFICE_URL`, `ERP_OFFICE_JWT_SECRET` (same value) and `CAMPUS_PUBLIC_URL`
here. The editor page is served at `/office/editor/{token}`, the document feed
at `/office/files/{token}` and the save callback at `/office/callback/{token}`;
all three use short-lived signed tokens.

## Kubernetes deployment

`Deployment/README.md` covers the full install on a fresh Ubuntu server:
k3s, the app image, kustomize overlays, the daily backup CronJob and the
restore script. The scripts are `Deployment/scripts/*.sh`; configuration is
`Deployment/.env`.

## Local start

```bash
docker compose up -d postgres
export DATABASE_URL=postgres://campus:campus@127.0.0.1:5433/campus
sqlx migrate run --source migrations
cargo run -p campus-db --example seed_demo
cargo run -p campus-web --features server
```

The server also migrates and seeds automatically on start when
`CAMPUS_SEED_DEMO` is enabled.

## Production-ish start

```bash
docker compose up -d --build
```

Compose runs Postgres and the app. For a real deployment set a real
`CAMPUS_ENCRYPTION_KEY`, `CAMPUS_COOKIE_SECURE=true` behind TLS, and disable
demo seeding.

### Database role

RLS only protects when the app connects as a non-owner role:

```sql
CREATE ROLE campus_app LOGIN PASSWORD '...' NOSUPERUSER NOBYPASSRLS;
GRANT CONNECT ON DATABASE campus TO campus_app;
GRANT USAGE ON SCHEMA public TO campus_app;
GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO campus_app;
GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO campus_app;
ALTER DEFAULT PRIVILEGES IN SCHEMA public
  GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO campus_app;
```

Migrations/seed run as the owner; the app uses `campus_app` in `DATABASE_URL`.

## Health and observability

- `GET /health` → `ok` or `unavailable` (database ping).
- `GET /metrics` → Prometheus text (`campusrs_up`, `campusrs_db_up`).
- Structured `tracing` logs on stdout.

## Demo credentials

Password `Campus@123` for `admin`, `registrar`, `accountant`, `exam`, `hod`,
`faculty`, `librarian`, `warden`, `transport`, `hr`, `student`, `parent`,
`applicant` at `@demo.campusrs.test`.

## Backup and restore

```bash
# backup
docker exec campusrs-postgres pg_dump -U campus -Fc campus > campus-$(date +%F).dump
# restore into an empty database
docker exec -i campusrs-postgres pg_restore -U campus -d campus --clean --if-exists < campus-2026-12-07.dump
```

Uploaded documents live on the file store, not in the database; back them up
too. Soft-deleted records are retained for the institution's retention period
and purged by a maintenance job.

## Common issues

- **`Couldn't read public directory at target/debug/public`**: Dioxus expects a
  static assets directory when running the server binary directly. Create it
  (`mkdir -p target/debug/public`) or use `dx serve`.
- **`migration N was previously applied but has been modified`**: never edit an
  applied migration. Restore it, or reset a dev database with
  `sqlx database drop -y && sqlx database create && sqlx migrate run`.
- **Empty lists**: ensure the connection runs with `app.tenant_id` set (tenant
  transaction) and the seed rows exist.
- **Login fails for demo users**: the demo users are only created when the
  institution is absent; re-create the database to re-seed.

## Key rotation

Sensitive fields are encrypted with `CAMPUS_ENCRYPTION_KEY`. Rotate by
decrypting with the old key and re-encrypting with the new one in one
maintenance script, then deploy the new key. Never rotate without
re-encrypting first.
