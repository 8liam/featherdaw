//! Aborts on allocation inside `assert_no_alloc` blocks when `alloc-check` is on.

#[cfg(feature = "alloc-check")]
#[global_allocator]
static ALLOCATOR: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;
