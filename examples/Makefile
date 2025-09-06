cc=${WASI_SDK_PATH}/bin/clang

all: wasm

wasm: env.wasm file_create.wasm loop.wasm ls.wasm udp-server-wasip2.wasm

env.wasm: env.c
	$(cc) -o $@ $<

file_create.wasm: file_create.c
	$(cc) -o $@ $<

loop.wasm: loop.c
	$(cc) -o $@ $<

ls.wasm: ls.c
	$(cc) -o $@ $<

udp-server-wasip2.wasm: udp-server.c
	$(cc) -o $@ $< --target=wasm32-wasip2

clean:
	rm -f ./*.wasm ./*.wat
