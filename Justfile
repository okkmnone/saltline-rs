set windows-shell := ["cmd.exe", "/c"]

_default:
    just --list

build:
    cargo build

check:
    cargo check
    cargo clippy

clean:
    cargo clean

fmt:
    cargo fmt

verify: fmt
    cargo test --workspace --all-features
    cargo clippy --workspace --all-targets --all-features -- -D warnings

debug: fmt
    cargo run

release: fmt
    cargo run --release
