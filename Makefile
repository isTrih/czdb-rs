.PHONY: all build-wasm test-rs bench-rs test-js test-all clean help

# Default target
all: help

# Build WASM for Node.js
build-wasm:
	wasm-pack build --target nodejs --release
	cp README.md pkg/README.md
	@echo "Build complete. You can now publish from the pkg directory:"
	@echo "cd pkg && npm publish"

# Run Rust tests
test-rs:
	cargo test --release

# Run Rust benchmarks
bench-rs:
	cargo test --release --test bench_rust -- --ignored --nocapture

# Run JS/WASM benchmarks
test-js: build-wasm
	cd npm-test && bun install --frozen-lockfile
	bun run npm-test/bench.ts

# Run all tests
test-all: test-rs bench-rs test-js

# Clean build artifacts
clean:
	cargo clean
	rm -rf pkg

# Show help
help:
	@echo "Available targets:"
	@echo "  build-wasm : Build WASM package for Node.js"
	@echo "  test-rs    : Run Rust tests (real files optional)"
	@echo "  bench-rs   : Run Rust benchmarks (CZDB_KEY or CZDB_SECRET)"
	@echo "  test-js    : Run JS/WASM benchmarks (CZDB_KEY or CZDB_SECRET)"
	@echo "  test-all   : Run all tests"
	@echo "  clean      : Clean build artifacts"
