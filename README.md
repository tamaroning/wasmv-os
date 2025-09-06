# WasmV

WasmV is an experimental library OS for WebAssembly runtimes.

WasmV exposes WASI, POSIX-like APIs, and provides a virtual network interface (TUN) to WebAssembly programs. Also, it is influenced by gVisor, a container runtime sandbox developed by Google.

We currently only support Wasmtime as a runtime and WASI Preview 1.

## Prerequisites

- Linux, macOS, or other Unix-like OSs
- Cargo & Rust

## Build

```bash
git clone git@github.com:tamaroning/wasmv-os.git
cd wasmv-os
cargo build --workspace
```

## Try Wasmtime linked with WasmV

```bash
cargo run -p wasmv-wasmtime -- --preopen-dir examples/ls.wasm
```

For more details, run `cargo run -p wasmv-wasmtime -- --help`.

## Test

```bash
cargo test --workspace
```

## License

Apache 2.0 or MIT.
See also [NOTICE](./NOTICE) and third party licenses in [third_party/](./third_party/).
