//! `SafeString` must not free memory that still holds what was in it.
//!
//! This is its own test binary because it replaces the global allocator.

use rtoolbox::safe_string::SafeString;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

thread_local! {
    /// How many `?` this thread has freed, or `None` when not counting.
    static LEFT: Cell<Option<usize>> = const { Cell::new(None) };
}

struct Inspector;

#[global_allocator]
static ALLOCATOR: Inspector = Inspector;

// SAFETY: Everything is passed on to `System`. The default `realloc` is kept because it
// always moves to a new block.
unsafe impl GlobalAlloc for Inspector {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: The caller upholds the contract. Zeroed so that `dealloc` can read it all.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // Fails while the thread ends.
        if let Ok(Some(left)) = LEFT.try_with(Cell::get) {
            // SAFETY: The block is still allocated, and was zeroed by `alloc`.
            let block = unsafe { std::slice::from_raw_parts(ptr, layout.size()) };
            let found = block.iter().filter(|byte| **byte == b'?').count();
            LEFT.set(Some(left + found));
        }
        // SAFETY: The caller upholds the contract.
        unsafe { System.dealloc(ptr, layout) }
    }
}

/// Counts the `?` in the memory that `f` frees.
fn left_by(f: impl FnOnce()) -> usize {
    LEFT.set(Some(0));
    f();
    LEFT.take().unwrap()
}

#[test]
fn growing_wipes_the_memory_it_outgrows() {
    let left = left_by(|| {
        let mut string = SafeString::new();
        for _ in 0..100 {
            string.push('?');
        }
    });
    assert_eq!(left, 0);
}

#[test]
fn growing_makes_room_for_any_character() {
    for length in 1..=8 {
        let left = left_by(|| {
            // Starts without spare capacity.
            let mut string = SafeString::from("?".repeat(length));
            string.push('🚲');
            string.push('🚲');
        });
        assert_eq!(left, 0, "after {length} characters");
    }
}

#[test]
fn dropping_wipes_removed_characters() {
    let left = left_by(|| {
        let mut string = SafeString::from("????????");
        string.truncate(3);
        string.clear();
    });
    assert_eq!(left, 0);
}

#[test]
fn into_inner_wipes_removed_characters() {
    let mut string = SafeString::from("abc?????");
    string.truncate(3);

    let mut bytes = string.into_inner().into_bytes();
    assert_eq!(bytes, b"abc");
    // SAFETY: The whole capacity was zeroed by `alloc`.
    unsafe { bytes.set_len(bytes.capacity()) };
    assert!(bytes[3..].iter().all(|byte| *byte == 0));
}

#[test]
fn push_appends_like_string() {
    let mut string = SafeString::new();
    let mut expected = String::new();
    for c in "aé€🚲".chars().cycle().take(100) {
        string.push(c);
        expected.push(c);
        assert_eq!(*string, expected);
    }
}
