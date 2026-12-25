# Build stage
FROM rust:slim-trixie AS builder

# Create a new empty shell project
WORKDIR /usr/src/ward-rs

# Copy dependencies and build them first (caching)
COPY Cargo.toml Cargo.lock ./
RUN mkdir src && echo "fn main() {}" > src/main.rs
RUN cargo build --locked --release
RUN rm -rf src

# Copy the actual source code and templates
COPY src ./src
COPY templates ./templates
COPY assets ./assets

# Ensure cargo rebuilds the binary
RUN touch src/main.rs
RUN cargo build --locked --release

# Production stage
FROM debian:trixie-slim

WORKDIR /app

RUN useradd --system --no-create-home ward_user && chown ward_user /app
COPY --from=builder /usr/src/ward-rs/target/release/ward-rs /usr/local/bin/ward-rs
USER ward_user

EXPOSE 4000
ENTRYPOINT ["/usr/local/bin/ward-rs"]
