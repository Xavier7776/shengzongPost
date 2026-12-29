FROM rust:1.100.1-bookworm AS builder
WORKDIR /app
ENV CARGO_TARGET_DIR=/build RUSTUP_TOOLCHAIN=1.101.0
RUN rustup toolchain install 1.101.0 --profile minimal --target wasm32-unknown-unknown && rustup default 1.101.0 && \
    curl -fsSL --retry 3 https://github.com/wasm-bindgen/wasm-bindgen/releases/download/0.2.108/wasm-bindgen-0.2.108-x86_64-unknown-linux-musl.tar.gz -o /tmp/bindgen.tar.gz && \
    echo "d15d7e476feec78d0ec9edc27b8f77279ec7a3e6227756e7036e5cd2066800f4  /tmp/bindgen.tar.gz" | sha256sum -c - && \
    tar -xzf /tmp/bindgen.tar.gz --strip-components=1 -C /usr/local/bin --wildcards '*/wasm-bindgen'
COPY __tests__/fixtures/search-relevance-queries.json __tests__/fixtures/
COPY native/ native/
COPY rust/Cargo.toml rust/Cargo.lock rust/
COPY rust/src/ rust/src/
COPY shared/ui/focusTimer.module.css shared/ui/
COPY features/desk/desk.module.css features/desk/
COPY features/notes/*.css features/notes/
COPY features/questions/bank.module.css features/questions/
COPY app/exams/*.json app/exams/*.css app/exams/
COPY app/exams/training/*.json app/exams/training/*.css app/exams/training/
COPY public/training/ public/training/
COPY public/*-share.png public/
COPY public/cursor-effects/ public/cursor-effects/
COPY public/logo.png public/favicon.ico public/manifest.json public/favicon-32x32.png public/apple-icon.png public/exam-notes.svg public/study-window*.webp public/
RUN sh native/build.sh

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends fonts-wqy-zenhei && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=builder /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/
COPY --from=builder /app/public/ public/
COPY --from=builder /app/native/assets/ native/assets/
COPY --from=builder /app/native/dist/ native/dist/
COPY --from=builder /app/native/container.sh native/
COPY --from=builder /build/release/mindstack-site native/
ENV PORT=8080
USER 65532:65532
CMD ["/bin/sh", "/app/native/container.sh"]
