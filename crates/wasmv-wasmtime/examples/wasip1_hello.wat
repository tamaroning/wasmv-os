(module
  ;; Import WASI fd_write function
  (import "wasi_snapshot_preview1" "fd_write"
    (func $fd_write (param i32 i32 i32 i32) (result i32)))

  ;; Define memory and export it
  (memory (export "memory") 1)

  ;; Store the string "Hello, world!\n" at memory offset 8
  (data (i32.const 8) "Hello, world!\n")

  ;; Define the _start function as the entry point
  (func $main (export "_start")
    (local $i i32)

    ;; Set up an iovec structure at memory offset 0
    (i32.store (i32.const 0) (i32.const 8))  ;; iov_base = address of the string
    (i32.store (i32.const 4) (i32.const 14)) ;; iov_len = length of the string (14 bytes)

    ;; Call fd_write to print "Hello, world!\n" to stdout (fd=1)
    (call $fd_write
      (i32.const 1)  ;; File descriptor 1 (stdout)
      (i32.const 0)  ;; Address of the iovec structure
      (i32.const 1)  ;; Number of iovec structures (1)
      (i32.const 20) ;; Address to store number of bytes written (unused)
    )
    drop
  )
)
