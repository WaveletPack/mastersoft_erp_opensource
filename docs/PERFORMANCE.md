# Performance

## Budgets from the brief

| Budget | Target |
| --- | --- |
| Initial web route | ≤ 150 KB gzip (wasm + JS + CSS above the fold) |
| Interactive | ≤ 2.5 s on Slow 4G + 4× CPU |
| Desktop cold start | ≤ 1 s |
| Desktop idle RAM | ≤ 150 MB |
| Desktop binary | ≤ 15 MB |
| Android APK | ≤ 25 MB |
| Lists | 10,000+ rows at 60 fps, server-side paging |
| Hot list p95 | ≤ 100 ms on 50k students |

## How to reproduce

```bash
# SSR document timing and size (server running on 127.0.0.1:8080)
for i in 1 2 3; do
  curl -s -o /dev/null -w "time=%{time_total}s bytes=%{size_download}\n" http://127.0.0.1:8080/
done
curl -s http://127.0.0.1:8080/ | gzip -c | wc -c

# 50k-student directory benchmark (inserts 50k rows, measures, rolls back)
DATABASE_URL=postgres://campus:campus@127.0.0.1:5433/campus \
  cargo run --release -p campus-db --example bench_students
```

## Measured in this environment

### Web client bundle (budget: 150 KB gzip)

Measured with `wasm-bindgen 0.2.130 --target web` and `wasm-opt -Oz`
(binaryen 134) on `cargo build -p campus-web --no-default-features --features web
--target wasm32-unknown-unknown --release`:

| Build | wasm raw | wasm gzip | JS gzip |
| --- | --- | --- | --- |
| Default release profile | 4.78 MB | 1.67 MB | 14 KB |
| LTO + `opt-level=z` + `codegen-units=1` | 3.08 MB | **1.11 MB** | 14 KB |

The 150 KB budget is **not met**: the HTML route is only 6.2 KB gzipped, but
the wasm client is about 1.1 MB gzipped even with size-oriented settings. The
whole 20-module UI ships as one Dioxus wasm binary; per-route code splitting
needs the `dx` pipeline, which is not installed here, and even that would not
close a 7× gap. Reducing it further needs a smaller UI dependency surface or a
different rendering strategy, not a tuning change.

### SSR login route

Local Postgres with the seeded demo institution, debug server build, three
runs:

```
time=0.003438s bytes=27700
time=0.001987s bytes=27700
time=0.002031s bytes=27700
gzip: 6232 bytes
```

The initial HTML route is about 6.2 KB gzipped, far under the 150 KB budget.
The wasm bundle is not included in that number and has not been measured in a
release `dx build` (the `dx` CLI is not installed in this environment).

### 50k-student directory list (p95 budget 100 ms)

`cargo run --release -p campus-db --example bench_students`, 30 samples per
scenario:

```
no filter, offset 0                        p50=  64.72 ms  p95=  69.39 ms
no filter, offset 25k                      p50=  88.30 ms  p95=  97.94 ms
search 'Bench Student 1', offset 0         p50=  69.25 ms  p95=  74.67 ms
status=active + search 'bench42', offset 0 p50=  63.76 ms  p95=  67.29 ms
```

Every scenario stays within the 100 ms budget; deep offsets are the slowest
case as expected.

## Not measurable in this environment

- **Interactive time (Slow 4G + 4× CPU)**: the bundle size above is measured,
  but hydration timing needs a real browser, and none is connected to this
  session.
- **Desktop cold start, idle RAM and binary size; Android APK size**: the
  platform SDKs (WebKitGTK, Android NDK, Xcode) are absent.
- **10k-row scrolling at 60 fps**: the virtual table's mounted window is
  unit-tested (≤ 20 rows mounted for 10,000), but frame rate needs a real
  browser or device.

## Implemented measures

- Server-side filtering/sorting/pagination; limits clamped to 200.
- Indexed hot paths: tenant+status, due dates, trigram student search,
  composite marks/attendance indexes.
- Dashboard counters in one round trip (scalar subqueries), no N+1.
- SSR first paint; CSS inlined (no render-blocking fetch); no web fonts, no
  icon fonts, no images in the shell.
- CSS containment on shell/tables, transform/opacity animations only, no
  blur/gradients, lite mode disables motion.
- `prefers-reduced-motion` respected; 44 px mobile targets; print styles.
- Fine-grained Dioxus signals; integer money arithmetic; no large clones in
  list renderers.
- Keyset-ready cursor encoding in the student repository.
