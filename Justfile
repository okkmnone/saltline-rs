set windows-shell := ["cmd.exe", "/c"]

_default:
    just --list

build:
    cargo build

check:
    cargo check

clippy:
    cargo clippy -- -A warnings

clean:
    cargo clean

fix:
    cargo fix --allow-dirty

fmt:
    cargo fmt

verify:
    cargo test --workspace --all-features
    cargo clippy --workspace --all-targets --all-features -- -D warnings

debug: fmt
    cargo run

release: fmt
    cargo run --release
