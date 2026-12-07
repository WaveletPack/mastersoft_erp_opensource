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

## Measured in this environment

SSR document for the login route (seeded demo DB, local Postgres, debug
server, three runs):

```
time=0.002694s bytes=26975
time=0.002474s bytes=26975
time=0.002439s bytes=26975
gzip: 6154 bytes
inline CSS: 24356 bytes
```

The initial HTML route is 6.2 KB gzipped, far under the 150 KB budget. The
wasm bundle is not included in that number and has not been measured in a
release `dx build`.

Not measured: Slow-4G interactive time, desktop cold start/RAM/binary, APK
size, 10k-row scrolling, 50k-student query p95. Those require the wasm release
build and platform SDKs (see FINAL_REPORT.md).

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

## Reproducing

The commands and numbers above are reproducible with the running server:
`curl -s -o /tmp/page.html -w '%{time_total} %{size_download}' http://127.0.0.1:8080/`
then `gzip -c /tmp/page.html | wc -c`.

A 50k-student load script and a 10k-row scroll profile are not yet committed.
