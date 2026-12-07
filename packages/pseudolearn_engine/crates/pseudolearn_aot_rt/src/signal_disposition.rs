#[cfg(unix)]
const BROKEN_PIPE_SIGNAL: std::ffi::c_int = 13;
#[cfg(unix)]
const IGNORE_DISPOSITION: usize = 1;

#[cfg(unix)]
unsafe extern "C" {
    fn signal(signal_number: std::ffi::c_int, disposition: usize) -> usize;
}

#[cfg(unix)]
pub(crate) fn ignore_broken_pipe_before_threads_start() {
    let _previous = unsafe { signal(BROKEN_PIPE_SIGNAL, IGNORE_DISPOSITION) };
}

#[cfg(not(unix))]
pub(crate) fn ignore_broken_pipe_before_threads_start() {}
