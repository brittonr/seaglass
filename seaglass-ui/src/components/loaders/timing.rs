//! Deterministic minimum-visibility loading transitions and delay scheduling.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct LoaderState {
    pub(super) keep_visible: bool,
    pub(super) loading_generation: u64,
    pub(super) previous_loading: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct HideLoaderTimer {
    pub(super) loading_generation: u64,
    pub(super) delay_ms: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LoadingTransition {
    was_loading: bool,
    is_loading: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct LoaderVisibility {
    pub(super) is_loading: bool,
    pub(super) keep_visible: bool,
}

pub(super) type LoaderDelayFuture = std::pin::Pin<Box<dyn std::future::Future<Output = ()> + 'static>>;

const fn starts_loading_cycle(transition: LoadingTransition) -> bool {
    transition.is_loading && !transition.was_loading
}

pub(super) fn should_show_loader(visibility: LoaderVisibility) -> bool {
    visibility.is_loading || visibility.keep_visible
}

pub(super) fn timeout_millis(min_loading_time_ms: u64) -> u32 {
    min_loading_time_ms.min(u32::MAX as u64) as u32
}

pub(super) fn loader_delay_future(delay_ms: u32) -> LoaderDelayFuture {
    #[cfg(test)]
    if let Some(controller) = super::active_test_timer_controller() {
        return Box::pin(async move {
            let timer = controller.schedule(delay_ms);
            if timer.await.is_err() {
                return;
            }
        });
    }

    Box::pin(gloo_timers::future::TimeoutFuture::new(delay_ms))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "loader delay clamping depends on the non-const Ord::min implementation on the pinned compiler"
    )
)]
pub(super) fn advance_loader_state(
    state: LoaderState,
    is_loading: bool,
    min_loading_time: u64,
) -> (LoaderState, Option<HideLoaderTimer>) {
    if state.keep_visible {
        debug_assert!(state.loading_generation > 0);
    }
    debug_assert!(state.loading_generation < u64::MAX);

    let is_loading_cycle_start = starts_loading_cycle(LoadingTransition {
        was_loading: state.previous_loading,
        is_loading,
    });
    let mut next_state = LoaderState {
        previous_loading: is_loading,
        ..state
    };

    if !is_loading_cycle_start {
        return (next_state, None);
    }

    next_state.loading_generation = next_state.loading_generation.saturating_add(1);

    if min_loading_time == 0 {
        next_state.keep_visible = false;
        return (next_state, None);
    }

    next_state.keep_visible = true;

    (
        next_state,
        Some(HideLoaderTimer {
            loading_generation: next_state.loading_generation,
            delay_ms: timeout_millis(min_loading_time),
        }),
    )
}

pub(super) const fn finish_hide_loader_timer(state: LoaderState, timer: HideLoaderTimer) -> LoaderState {
    if state.loading_generation != timer.loading_generation {
        return state;
    }

    LoaderState {
        keep_visible: false,
        ..state
    }
}
