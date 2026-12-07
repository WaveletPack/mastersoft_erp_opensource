# AGENTS.md

Conventions for anyone (human or agent) continuing CampusRS.

## Ground rules

- Rust stable, edition 2024, workspace resolver 3.
- No `unwrap()`/`expect()` in non-test code. Map errors instead.
- Money is `campus_domain::Money` (integer paise). Never use floats for money.
- Every tenant-owned query filters on `institution_id` and runs in a
  tenant-scoped transaction (`Db::begin_tenant`) so RLS applies.
- New tables must include `institution_id`, `created_at` and (usually)
  `updated_at`, plus indexes for every hot filter. The RLS hardening migration
  covers new tables automatically; re-run its DO block in a new migration.
- Do not edit an applied migration. Add a new numbered one.
- Tests: domain rules in the same file under `#[cfg(test)]`; DB/API tests go in
  integration test files and need `DATABASE_URL`.
- Keep the UI accessible: semantic HTML, labels, focus-visible, 44px touch
  targets, no color-only status.

## Ownership map

| Area | Crate |
| --- | --- |
| Business rules, shared types | `crates/domain` |
| SQL, migrations, seed | `crates/db`, `migrations/`, `seed/` |
| Server functions, auth, RBAC | `crates/api` |
| Design tokens and components | `crates/ui` (+ `assets/main.css`) |
| Screens and routes | `crates/app` |
| Platform launchers | `apps/*` |

## Build/verify

```bash
cargo fmt --all
cargo test -p campus-domain
cargo check -p campus-web --features server
cargo check -p campus-web --no-default-features --features web --target wasm32-unknown-unknown
```

If a crate cannot be built in this environment (Android/iOS/desktop), say so
in the change description instead of pretending.

## Style

- British/Indian product language: "institution", "programme" in prose but
  `program` in code.
- Keep comments about *why*, not *what*.
- Prefer small focused functions over clever abstractions.
