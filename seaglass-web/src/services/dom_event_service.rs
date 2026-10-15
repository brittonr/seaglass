//! Imperative shell: DOM event listener management.
//!
//! Encapsulates `window`/`document` event listener setup (resize, blur, mouseup)
//! behind platform-agnostic functions. All `web_sys`/`wasm_bindgen` usage for
//! global event listeners lives here.

use dioxus::prelude::*;

/// Get the current viewport dimensions (width, height) in CSS pixels.
///
/// On WASM, reads from `window.innerWidth/innerHeight`.
/// On native, returns a default of (1920, 1080).
#[allow(dead_code)]
pub fn get_viewport_dimensions() -> (f32, f32) {
    seaglass_ui::layout::get_viewport_dimensions()
}

/// Setup a window resize event listener that updates a viewport dimensions signal.
///
/// On WASM, attaches a `resize` listener to the browser `window`.
/// On native, this is a no-op.
#[allow(dead_code)] // Called from layout components via private modules
#[cfg_attr(not(target_arch = "wasm32"), allow(unused_variables))]
pub fn setup_window_resize_listener(
    viewport_dimensions: Signal<(f32, f32)>,
    get_dimensions: fn() -> (f32, f32),
) {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;

        let window = match web_sys::window() {
            Some(w) => w,
            None => {
                tracing::error!("Failed to get window object in WASM");
                return;
            }
        };

        let mut viewport_dimensions_clone = viewport_dimensions;
        let closure = wasm_bindgen::closure::Closure::<dyn FnMut()>::new(move || {
            viewport_dimensions_clone.set(get_dimensions());
        });

        let closure_ref = closure.as_ref().unchecked_ref();
        if let Err(e) = window.add_event_listener_with_callback("resize", closure_ref) {
            tracing::error!("Failed to add resize event listener: {:?}", e);
            return;
        }

        closure.forget();
    }
}

/// Setup failsafe listeners that call a cleanup closure on blur/mouseup.
///
/// Generic version for cases where the cleanup is more complex than just
/// clearing a signal (e.g., ending a drag operation on a service).
#[allow(dead_code)] // Called from layout components via private modules
#[cfg_attr(not(target_arch = "wasm32"), allow(unused_variables))]
pub fn setup_cleanup_on_blur_or_mouseup(
    should_cleanup: impl FnMut() -> bool + Clone + 'static,
    cleanup: impl FnMut() + Clone + 'static,
) {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;

        let window = match web_sys::window() {
            Some(w) => w,
            None => return,
        };

        let document = match window.document() {
            Some(d) => d,
            None => return,
        };

        // Document-level mouseup handler
        let mut should_cleanup_mouseup = should_cleanup.clone();
        let mut cleanup_mouseup = cleanup.clone();
        let mouseup_closure =
            wasm_bindgen::closure::Closure::<dyn FnMut(_)>::new(move |_: web_sys::MouseEvent| {
                if should_cleanup_mouseup() {
                    cleanup_mouseup();
                }
            });

        // Window blur handler
        let mut should_cleanup = should_cleanup;
        let mut cleanup = cleanup;
        let blur_closure = wasm_bindgen::closure::Closure::<dyn FnMut()>::new(move || {
            if should_cleanup() {
                cleanup();
            }
        });

        let mouseup_ref = mouseup_closure.as_ref().unchecked_ref();
        let blur_ref = blur_closure.as_ref().unchecked_ref();

        let _ = document.add_event_listener_with_callback("mouseup", mouseup_ref);
        let _ = window.add_event_listener_with_callback("blur", blur_ref);

        mouseup_closure.forget();
        blur_closure.forget();
    }
}

/// Setup failsafe event listeners for docking layout split + drag operations.
///
/// Uses `AtomicBool` guards to ensure each listener pair is registered exactly
/// once per page lifetime (handles Dioxus effect re-runs).
#[allow(dead_code)]
#[cfg(target_arch = "wasm32")]
pub fn setup_docking_failsafe_listeners<F1, F2, F3, F4>(
    split_should_cleanup: F1,
    split_cleanup: F2,
    drag_should_cleanup: F3,
    drag_cleanup: F4,
) where
    F1: FnMut() -> bool + Clone + 'static,
    F2: FnMut() + Clone + 'static,
    F3: FnMut() -> bool + Clone + 'static,
    F4: FnMut() + Clone + 'static,
{
    use std::sync::atomic::{AtomicBool, Ordering};
    static SPLIT_FAILSAFE_REGISTERED: AtomicBool = AtomicBool::new(false);
    static DRAG_FAILSAFE_REGISTERED: AtomicBool = AtomicBool::new(false);

    if !SPLIT_FAILSAFE_REGISTERED.swap(true, Ordering::SeqCst) {
        setup_cleanup_on_blur_or_mouseup(split_should_cleanup, split_cleanup);
    }

    if !DRAG_FAILSAFE_REGISTERED.swap(true, Ordering::SeqCst) {
        setup_cleanup_on_blur_or_mouseup(drag_should_cleanup, drag_cleanup);
    }
}
