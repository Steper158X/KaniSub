//! Which thread goes first when the processor is wanted by more than it has.

#[cfg(windows)]
fn set(priority: i32) {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThread() -> *mut std::ffi::c_void;
        fn SetThreadPriority(thread: *mut std::ffi::c_void, priority: i32) -> i32;
    }
    // SAFETY: this thread's own handle, and a value the function knows.
    unsafe { SetThreadPriority(GetCurrentThread(), priority) };
}

/// Lets everything else go before this thread, typing above all.
pub(crate) fn step_back() {
    #[cfg(windows)]
    set(-1);
}

/// This thread goes before the ordinary work of all programs. For those that
/// wait most of the time, and that somebody sees being late: a video would
/// leave pictures out while the machine is busy with something else.
pub fn step_up() {
    #[cfg(windows)]
    set(1);
}
