# SigmaOS-memory-manager

> Physical frame allocator — contiguous allocation, region reservation, statistics

Low-level memory management for SigmaOS: allocates physical frames with
contiguous-allocation support, reserves memory regions, and reports
allocator statistics (`src/vmem.rs`).

## Details

- **Kind:** binary + library (`sigmaos_memory_manager`)
- **Language:** Rust
- **Maturity:** Implemented — compiles and passes AAA unit tests
- **License:** GPL-3.0-or-later

## Build & Test

```sh
cargo build --release
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

## Usage

```sh
sigmaos-memory-manager [--help]
```

Provides the `frame-allocator`, `memory-regions`, and `mem-stats`
contracts declared in `COMPONENT.toml`.

## What's next

Buddy allocator, NUMA awareness, and page-table integration — see
`COMPONENT.toml`.

## See Also

- [SigmaOS-kernel](https://github.com/AaryanSinghChauhan09/SigmaOS-kernel)
- [SigmaOS-boot](https://github.com/AaryanSinghChauhan09/SigmaOS-boot)
