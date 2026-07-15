.PHONY: format check test build mac-app

format:
	cargo fmt --all

check:
	cargo fmt --all -- --check
	cargo clippy --all-targets --all-features

test:
	cargo test --all-targets

build:
	cargo build --release

mac-app:
	./build_macos_app.sh
