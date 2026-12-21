# Hyperion building stage
FROM rust:1.100.1 AS builder

WORKDIR /hyperion

# Main hyperion crates
COPY Cargo.toml .
COPY hyperion-core ./hyperion-core
COPY hyperion-value ./hyperion-value
COPY hyperion-lang ./hyperion-lang
COPY hyperion-runtime ./hyperion-runtime

# Event crates
COPY hyperion-kafka ./hyperion-kafka

# Store crates
COPY hyperion-sql ./hyperion-sql
COPY hyperion-mql ./hyperion-mql
COPY hyperion-cypher ./hyperion-cypher

# Hyperion features. Features are seperated by commas (FEATURES=...,...,...>)
ARG FEATURES=all

RUN cargo build --release -p hyperion-runtime --features ${FEATURES}

# Hyperion running stage
FROM builder AS runner
COPY --from=builder /hyperion/target/release/hyperion-runtime /hyperion-runtime

ENV CONFIG_FILE=""
ENV LOG_LEVEL=""

CMD ["/bin/bash", "-c", "exec /hyperion-runtime --config-file ${CONFIG_FILE} --log-level ${LOG_LEVEL}"]
