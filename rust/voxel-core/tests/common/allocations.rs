use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};

struct CountingAllocator;

thread_local! {
    // Made at compile time, so that reading it from the allocator neither
    // allocates nor unwinds. Only the calling thread is counted, which lets
    // the other tests of a binary run at the same time.
    static COUNTING: Cell<bool> = const { Cell::new(false) };
}
static BYTES: AtomicUsize = AtomicUsize::new(0);
static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);

struct Measuring;

impl Drop for Measuring {
    fn drop(&mut self) {
        COUNTING.with(|counting| counting.set(false));
    }
}

/// A reallocation counts the entire new request, not the net growth. One
/// measurement at a time on a thread.
pub fn measure<T>(operation: impl FnOnce() -> T) -> (T, usize, usize) {
    COUNTING.with(|counting| {
        assert!(!counting.replace(true), "a measurement inside another one");
    });
    let _measuring = Measuring;
    ALLOCATIONS.store(0, Ordering::SeqCst);
    BYTES.store(0, Ordering::SeqCst);
    let result = operation();
    COUNTING.with(|counting| counting.set(false));
    (
        result,
        ALLOCATIONS.load(Ordering::SeqCst),
        BYTES.load(Ordering::SeqCst),
    )
}

fn record(pointer: *mut u8, size: usize) -> *mut u8 {
    if !pointer.is_null() && COUNTING.with(Cell::get) {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        BYTES.fetch_add(size, Ordering::Relaxed);
    }
    pointer
}

// SAFETY: every allocation operation is forwarded to `System` with the exact
// pointer/layout contract received from the caller; the wrapper only observes
// successful returned pointers through non-panicking atomics.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: forwarding the caller-provided valid allocation layout.
        record(unsafe { System.alloc(layout) }, layout.size())
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        // SAFETY: the pointer/layout pair came from this allocator's `System`
        // delegation and is forwarded unchanged.
        unsafe { System.dealloc(pointer, layout) };
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: forwarding the caller-provided valid allocation layout.
        record(unsafe { System.alloc_zeroed(layout) }, layout.size())
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: the original pointer/layout pair and requested size are
        // forwarded unchanged to the allocator that created the allocation.
        record(
            unsafe { System.realloc(pointer, layout, new_size) },
            new_size,
        )
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;
