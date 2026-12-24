//! Work that must not hold up the interface.

use nsh_core::prelude::*;

/// Runs `task` to its end. `spawn` alone ends it with whatever started it: a
/// save asked for in a dialog would stop when that dialog closes.
pub fn start(task: impl Future<Output = ()> + 'static) {
    Owner::detached().run(|| spawn(task));
}

/// Runs `job` away from the interface where there is a thread for it. `None`
/// when the job panicked.
pub async fn run<T: Send + 'static>(job: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    #[cfg(not(target_arch = "wasm32"))]
    return blocking(job).await.ok();
    #[cfg(target_arch = "wasm32")]
    return Some(job());
}
