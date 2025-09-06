# WasmV Examples

## Prerequisites

Makefile and WASI-SDK are required to build examples.

To install WASI-SDK on Ubuntu, run the following commands:

```bash
apt install make
curl -L https://github.com/WebAssembly/wasi-sdk/releases/download/wasi-sdk-25/wasi-sdk-25.0-x86_64-linux.tar.gz | tar -xz
export WASI_SDK_PATH=$(pwd)/wasi-sdk-25.0
```

## Build

Use `make` to build examples:

```bash
cd examples
make
```
