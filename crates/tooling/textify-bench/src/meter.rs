//! Count requested Rust heap bytes in a separate build so atomic bookkeeping
//! never runs in the timed benchmarks.
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
static LIVE: AtomicUsize = AtomicUsize::new(0);
pub fn live() -> usize {
    LIVE.load(Relaxed)
}
struct Count;
#[global_allocator]
static ALLOC: Count = Count;
// SAFETY: every operation is forwarded unchanged to the same system allocator.
// The extra counters require no heap allocation.
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            add(l.size());
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Relaxed);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let q = unsafe { System.realloc(p, l, n) };
        if !q.is_null() {
            LIVE.fetch_sub(l.size(), Relaxed);
            add(n);
        }
        q
    }
}
static PEAK: AtomicUsize = AtomicUsize::new(0);
fn add(n: usize) {
    let total = LIVE.fetch_add(n, Relaxed) + n;
    PEAK.fetch_max(total, Relaxed);
}
pub fn reset() -> usize {
    let n = live();
    PEAK.store(n, Relaxed);
    n
}
pub fn peak() -> usize {
    PEAK.load(Relaxed)
}
