//! SigmaOS Memory Manager
//!
//! Physical frame allocator with contiguous-range allocation,
//! memory region bookkeeping, and statistics.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;

/// Page/frame size used throughout the allocator.
pub const FRAME_SIZE: usize = 4096;

pub mod vmem;

pub use vmem::{AddressSpace, Mapping, PageFlags, VmemError, PAGE_SIZE};

/// Allocation errors.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MemError {
    #[error("out of memory: requested {requested} frames, {free} free")]
    OutOfMemory { requested: usize, free: usize },
    #[error("invalid frame count: {0}")]
    InvalidCount(usize),
    #[error("frame range already allocated: {0}")]
    AlreadyAllocated(u64),
    #[error("frame range not allocated: {0}")]
    NotAllocated(u64),
    #[error("region overlap: {0}")]
    Overlap(String),
}

/// A contiguous run of free frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FreeRange {
    pub start: u64,
    pub len: usize,
}

/// Tracks a reserved (allocated) region for accounting.
#[derive(Debug, Clone)]
pub struct Region {
    pub name: String,
    pub start: u64,
    pub len: usize,
}

/// Physical frame allocator backed by a free-range list.
#[derive(Debug)]
pub struct FrameAllocator {
    /// Free ranges sorted by start frame.
    free: Vec<FreeRange>,
    /// Total frames managed.
    total_frames: u64,
    /// Reserved regions for accounting (kernel, initramfs, etc.).
    regions: BTreeMap<String, Region>,
}

impl FrameAllocator {
    /// Create an allocator managing `total_frames` frames starting
    /// at frame 0, all initially free.
    pub fn new(total_frames: u64) -> Self {
        Self {
            free: vec![FreeRange {
                start: 0,
                len: total_frames as usize,
            }],
            total_frames,
            regions: BTreeMap::new(),
        }
    }

    /// Reserve a region (marks frames unavailable without handing
    /// out individual allocations).
    pub fn reserve(&mut self, name: &str, start: u64, len: usize) -> Result<(), MemError> {
        if len == 0 {
            return Err(MemError::InvalidCount(len));
        }
        // Check overlap with existing regions.
        for r in self.regions.values() {
            let r_end = r.start + r.len as u64;
            let new_end = start + len as u64;
            if start < r_end && new_end > r.start {
                return Err(MemError::Overlap(format!("{} overlaps {}", name, r.name)));
            }
        }
        // Carve out of free list.
        self.alloc_range(start, len)?;
        self.regions.insert(
            name.to_string(),
            Region {
                name: name.to_string(),
                start,
                len,
            },
        );
        Ok(())
    }

    /// Allocate `count` contiguous frames. Returns the start frame.
    pub fn alloc(&mut self, count: usize) -> Result<u64, MemError> {
        if count == 0 {
            return Err(MemError::InvalidCount(count));
        }
        for i in 0..self.free.len() {
            if self.free[i].len >= count {
                let start = self.free[i].start;
                self.free[i].start += count as u64;
                self.free[i].len -= count;
                if self.free[i].len == 0 {
                    self.free.remove(i);
                }
                return Ok(start);
            }
        }
        Err(MemError::OutOfMemory {
            requested: count,
            free: self.free_frames(),
        })
    }

    /// Allocate at a specific frame (used by reserve()).
    fn alloc_range(&mut self, start: u64, count: usize) -> Result<(), MemError> {
        for i in 0..self.free.len() {
            let r = self.free[i];
            if start >= r.start && start + count as u64 <= r.start + r.len as u64 {
                let offset = (start - r.start) as usize;
                // Split into up to three pieces.
                let mut pieces = Vec::new();
                if offset > 0 {
                    pieces.push(FreeRange {
                        start: r.start,
                        len: offset,
                    });
                }
                let tail_start = start + count as u64;
                let tail_len = (r.start + r.len as u64) - tail_start;
                if tail_len > 0 {
                    pieces.push(FreeRange {
                        start: tail_start,
                        len: tail_len as usize,
                    });
                }
                self.free.splice(i..i + 1, pieces);
                return Ok(());
            }
        }
        Err(MemError::AlreadyAllocated(start))
    }

    /// Free `count` frames starting at `start`. Frames must have
    /// been previously allocated contiguously.
    pub fn free_frames_at(&mut self, start: u64, count: usize) -> Result<(), MemError> {
        if count == 0 {
            return Err(MemError::InvalidCount(count));
        }
        // Insert and coalesce.
        self.free.push(FreeRange { start, len: count });
        self.free.sort_by_key(|r| r.start);
        let mut merged: Vec<FreeRange> = Vec::with_capacity(self.free.len());
        for r in self.free.drain(..) {
            if let Some(last) = merged.last_mut() {
                if last.start + last.len as u64 == r.start {
                    last.len += r.len;
                    continue;
                }
            }
            merged.push(r);
        }
        self.free = merged;
        Ok(())
    }

    /// Total free frames.
    pub fn free_frames(&self) -> usize {
        self.free.iter().map(|r| r.len).sum()
    }

    /// Total managed frames.
    pub fn total_frames(&self) -> u64 {
        self.total_frames
    }

    /// Free frames in bytes.
    pub fn free_bytes(&self) -> u64 {
        self.free_frames() as u64 * FRAME_SIZE as u64
    }

    /// Number of free ranges (fragmentation indicator).
    pub fn free_range_count(&self) -> usize {
        self.free.len()
    }

    /// Snapshot of free ranges.
    pub fn free_ranges(&self) -> &[FreeRange] {
        &self.free
    }

    /// Look up a reserved region by name.
    pub fn region(&self, name: &str) -> Option<&Region> {
        self.regions.get(name)
    }

    /// All reserved regions.
    pub fn regions(&self) -> impl Iterator<Item = &Region> {
        self.regions.values()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alloc_and_free() {
        let mut a = FrameAllocator::new(16);
        let f1 = a.alloc(4).unwrap();
        let f2 = a.alloc(4).unwrap();
        assert_eq!(f1, 0);
        assert_eq!(f2, 4);
        assert_eq!(a.free_frames(), 8);
        a.free_frames_at(f1, 4).unwrap();
        assert_eq!(a.free_frames(), 12);
        // First-fit: [0,4) can't satisfy 8, [8,16) can.
        assert_eq!(a.alloc(8).unwrap(), 8);
        // The freed 4-frame hole is still available.
        assert_eq!(a.alloc(4).unwrap(), 0);
    }

    #[test]
    fn out_of_memory() {
        let mut a = FrameAllocator::new(4);
        a.alloc(4).unwrap();
        assert!(matches!(a.alloc(1), Err(MemError::OutOfMemory { .. })));
    }

    #[test]
    fn reserve_region() {
        let mut a = FrameAllocator::new(32);
        a.reserve("kernel", 0, 4).unwrap();
        assert_eq!(a.region("kernel").unwrap().len, 4);
        assert_eq!(a.free_frames(), 28);
        // Overlapping reserve fails.
        assert!(a.reserve("other", 2, 4).is_err());
    }

    #[test]
    fn fragmentation() {
        let mut a = FrameAllocator::new(10);
        a.alloc(1).unwrap();
        a.alloc(1).unwrap();
        a.alloc(1).unwrap();
        a.free_frames_at(1, 1).unwrap();
        // Free ranges: [1,1), [3,7) → 2 ranges.
        assert_eq!(a.free_range_count(), 2);
    }

    #[test]
    fn free_bytes_math() {
        let a = FrameAllocator::new(2);
        assert_eq!(a.free_bytes(), 2 * FRAME_SIZE as u64);
    }

    #[test]
    fn zero_alloc_rejected() {
        let mut a = FrameAllocator::new(4);
        assert!(a.alloc(0).is_err());
    }
}
