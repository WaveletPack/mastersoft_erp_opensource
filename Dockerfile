# syntax=docker/dockerfile:1
FROM rust:1.100-bookworm AS builder
WORKDIR /app
COPY . .
RUN cargo build --release -p campus-web --features server

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=builder /app/target/release/campusrs /usr/local/bin/campusrs
# Dioxus serves static assets from ./public; SSR works with an empty directory.
RUN mkdir -p /app/public /data/uploads \
    && useradd --system --uid 10001 --user-group --home-dir /app --shell /usr/sbin/nologin campus \
    && chown -R campus:campus /app /data
ENV IP=0.0.0.0 \
    PORT=8080 \
    CAMPUS_ENV=production
USER campus
EXPOSE 8080
CMD ["campusrs"]
