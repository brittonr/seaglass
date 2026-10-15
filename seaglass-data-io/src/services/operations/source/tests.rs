use std::future::Future;

mod budget;
mod formats;
mod json;
mod xml;

fn test_waker() -> std::task::Waker {
    unsafe fn clone(_: *const ()) -> std::task::RawWaker {
        std::task::RawWaker::new(std::ptr::null(), &VTABLE)
    }
    unsafe fn wake(_: *const ()) {}
    unsafe fn wake_by_ref(_: *const ()) {}
    unsafe fn drop(_: *const ()) {}

    static VTABLE: std::task::RawWakerVTable =
        std::task::RawWakerVTable::new(clone, wake, wake_by_ref, drop);
    let raw = std::task::RawWaker::new(std::ptr::null(), &VTABLE);
    // SAFETY: the test waker never dereferences the null data pointer and
    // all vtable callbacks are no-ops suitable for polling futures that are
    // expected to complete immediately in these unit tests.
    unsafe { std::task::Waker::from_raw(raw) }
}

fn block_on_ready<F: Future>(future: F) -> Option<F::Output> {
    let waker = test_waker();
    let mut context = std::task::Context::from_waker(&waker);
    let mut pinned = Box::pin(future);
    match Future::poll(pinned.as_mut(), &mut context) {
        std::task::Poll::Ready(output) => Some(output),
        std::task::Poll::Pending => {
            assert!(false, "import future should not suspend");
            None
        }
    }
}

fn ok_or_return<T, E: std::fmt::Debug>(result: Result<T, E>, context: &str) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(error) => {
            assert!(false, "{context}: {error:?}");
            None
        }
    }
}

fn err_or_return<T: std::fmt::Debug, E>(result: Result<T, E>, context: &str) -> Option<E> {
    match result {
        Ok(value) => {
            assert!(false, "{context}: unexpected success {value:?}");
            None
        }
        Err(error) => Some(error),
    }
}

fn tempdir_or_return(context: &str) -> Option<tempfile::TempDir> {
    ok_or_return(tempfile::tempdir(), context)
}

fn path_str_or_return<'a>(path: &'a std::path::Path, context: &str) -> Option<&'a str> {
    match path.to_str() {
        Some(path) => Some(path),
        None => {
            assert!(false, "{context}: path should be UTF-8");
            None
        }
    }
}
