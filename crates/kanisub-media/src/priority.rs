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

/// On Linux `nice` is of a thread, whatever POSIX says.
#[cfg(target_os = "linux")]
fn be_nice(by: i32) {
    unsafe extern "C" {
        fn setpriority(which: i32, who: u32, nice: i32) -> i32;
    }
    // SAFETY: 0 and 0 are this thread. Refused, it stays as it is.
    unsafe { setpriority(0, 0, by) };
}

/// Lets everything else go before this thread, typing above all.
pub(crate) fn step_back() {
    #[cfg(windows)]
    set(-1);
    #[cfg(target_os = "linux")]
    be_nice(5);
}

/// This thread goes before the ordinary work of all programs. For those that
/// wait most of the time, and that somebody sees being late: a video would
/// leave pictures out while the machine is busy with something else. Linux lets
/// only the administrator do so.
pub fn step_up() {
    #[cfg(windows)]
    set(1);
}
