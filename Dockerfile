# Multi-stage build for the CampusRS web server (SSR).
FROM rust:1.100-bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release -p campus-web --features server

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=build /src/target/release/campusrs /usr/local/bin/campusrs
# Dioxus serves static assets from ./public; the wasm bundle (built with dx)
# is copied there by the deployment pipeline.
RUN mkdir -p /app/public
ENV IP=0.0.0.0 \
    PORT=8080
EXPOSE 8080
CMD ["campusrs"]
