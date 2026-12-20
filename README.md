# SigmaOS-memory-manager

Physical memory management for SigmaOS.

- `FrameAllocator` — free-range-list allocator with contiguous allocation
- `reserve` — carve out regions (kernel, initramfs) with overlap detection
- `free_frames_at` — freeing with automatic range coalescing
- Statistics: free frames/bytes, fragmentation (free range count)

## Usage

```rust
use sigmaos_memory_manager::FrameAllocator;

let mut mm = FrameAllocator::new(1 << 20); // 1M frames
mm.reserve("kernel", 0, 256)?;
let frames = mm.alloc(16)?; // 16 contiguous frames
mm.free_frames_at(frames, 16)?;
```

## Build & Test

```sh
cargo build
cargo test
cargo clippy
cargo fmt
```

## See Also

- [SigmaOS-allocators](https://github.com/AaryanSinghChauhan09/SigmaOS-allocators) — kernel heap allocators
- [SigmaOS-vfs](https://github.com/AaryanSinghChauhan09/SigmaOS-vfs) — virtual filesystem layer
