use dioxus::prelude::*;

const LOADER_DOT_CLASS: &str = "loader-dot";
const LOADER_BAR_CLASS: &str = "loader-bar";
const PULSE_RING_CLASS: &str = "pulse-ring";
const SKELETON_AVATAR_CLASS: &str = "skeleton-avatar";
const SKELETON_CONTENT_CLASS: &str = "skeleton-content";
const SKELETON_LINE_CLASS: &str = "skeleton-line";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoaderType {
    Dots,
    Bars,
    Pulse,
    Skeleton,
}

#[derive(Props, Clone, PartialEq)]
pub struct LoaderProps {
    /// The loader type
    #[props(default = LoaderType::Dots)]
    pub loader_type: LoaderType,

    /// Number of items (for dots/bars)
    #[props(default = 3)]
    pub count: usize,

    /// Additional CSS classes
    #[props(default = String::new())]
    pub class: String,

    /// Optional test ID for E2E testing
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[component]
pub fn Loader(props: LoaderProps) -> Element {
    let loader_type = loader_type_to_meteorite(props.loader_type);
    let class = loader_legacy_classes(props.loader_type, &props.class);

    if props.loader_type == LoaderType::Skeleton {
        return rsx! {
            SkeletonLoader {
                class: props.class,
                testid: props.testid,
            }
        };
    }

    rsx! {
        met_widgets::loader::Loader {
            loader_type,
            count: props.count,
            class,
            dot_class: LOADER_DOT_CLASS.to_string(),
            bar_class: LOADER_BAR_CLASS.to_string(),
            pulse_ring_class: PULSE_RING_CLASS.to_string(),
            testid: props.testid,
        }
    }
}

#[derive(Props, Clone, PartialEq)]
pub struct SkeletonLoaderProps {
    /// Number of skeleton lines
    #[props(default = 3)]
    pub lines: usize,

    /// Whether to show avatar placeholder
    #[props(default = false)]
    pub has_avatar_placeholder: bool,

    /// Additional CSS classes
    #[props(default = String::new())]
    pub class: String,

    /// Optional test ID for E2E testing
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[component]
pub fn SkeletonLoader(props: SkeletonLoaderProps) -> Element {
    let class = skeleton_loader_classes(&props.class);

    rsx! {
        met_widgets::loader::SkeletonLoader {
            lines: props.lines,
            show_avatar: props.has_avatar_placeholder,
            class,
            avatar_class: SKELETON_AVATAR_CLASS.to_string(),
            content_class: SKELETON_CONTENT_CLASS.to_string(),
            line_class: SKELETON_LINE_CLASS.to_string(),
            testid: props.testid,
        }
    }
}

const fn loader_type_to_meteorite(loader_type: LoaderType) -> met_widgets::loader::LoaderType {
    match loader_type {
        LoaderType::Dots => met_widgets::loader::LoaderType::Dots,
        LoaderType::Bars => met_widgets::loader::LoaderType::Bars,
        LoaderType::Pulse => met_widgets::loader::LoaderType::Pulse,
        LoaderType::Skeleton => met_widgets::loader::LoaderType::Skeleton,
    }
}

fn loader_legacy_classes(loader_type: LoaderType, extra_class: &str) -> String {
    join_classes(&["loader", loader_type_class(loader_type), extra_class])
}

fn skeleton_loader_classes(extra_class: &str) -> String {
    join_classes(&["skeleton-loader", extra_class])
}

const fn loader_type_class(loader_type: LoaderType) -> &'static str {
    match loader_type {
        LoaderType::Dots => "loader-dots",
        LoaderType::Bars => "loader-bars",
        LoaderType::Pulse => "loader-pulse",
        LoaderType::Skeleton => "",
    }
}

fn join_classes(classes: &[&str]) -> String {
    classes
        .iter()
        .copied()
        .filter(|class| !class.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Props, Clone, PartialEq)]
pub struct ContentLoaderProps {
    /// Whether content is loading
    pub is_loading: bool,

    /// Content to show when not loading
    pub children: Element,

    /// Custom loader element
    pub loader: Option<Element>,

    /// Minimum loading time in ms to prevent flashing
    #[props(default = 0)]
    pub min_loading_time: u64,

    /// Additional CSS classes
    #[props(default = String::new())]
    pub class: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LoaderState {
    keep_visible: bool,
    loading_generation: u64,
    previous_loading: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct HideLoaderTimer {
    loading_generation: u64,
    delay_ms: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LoadingTransition {
    was_loading: bool,
    is_loading: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LoaderVisibility {
    is_loading: bool,
    keep_visible: bool,
}

type LoaderDelayFuture = std::pin::Pin<Box<dyn std::future::Future<Output = ()> + 'static>>;

const fn starts_loading_cycle(transition: LoadingTransition) -> bool {
    transition.is_loading && !transition.was_loading
}

fn should_show_loader(visibility: LoaderVisibility) -> bool {
    visibility.is_loading || visibility.keep_visible
}

fn timeout_millis(min_loading_time_ms: u64) -> u32 {
    min_loading_time_ms.min(u32::MAX as u64) as u32
}

fn loader_delay_future(delay_ms: u32) -> LoaderDelayFuture {
    #[cfg(test)]
    if let Some(controller) = active_test_timer_controller() {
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
fn advance_loader_state(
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

const fn finish_hide_loader_timer(state: LoaderState, timer: HideLoaderTimer) -> LoaderState {
    if state.loading_generation != timer.loading_generation {
        return state;
    }

    LoaderState {
        keep_visible: false,
        ..state
    }
}

#[cfg(test)]
#[derive(Default)]
struct TestTimerController {
    pending: std::sync::Mutex<Vec<PendingTestTimer>>,
}

#[cfg(test)]
struct PendingTestTimer {
    delay_ms: u32,
    sender: tokio::sync::oneshot::Sender<()>,
}

#[cfg(test)]
impl TestTimerController {
    fn schedule(&self, delay_ms: u32) -> tokio::sync::oneshot::Receiver<()> {
        let (sender, receiver) = tokio::sync::oneshot::channel();
        self.pending
            .lock()
            .unwrap()
            .push(PendingTestTimer { delay_ms, sender });
        receiver
    }

    fn pending_delays(&self) -> Vec<u32> {
        self.pending
            .lock()
            .unwrap()
            .iter()
            .map(|timer| timer.delay_ms)
            .collect()
    }

    fn resolve_next(&self) {
        let timer = self.pending.lock().unwrap().remove(0);
        timer.sender.send(()).unwrap();
    }
}

#[cfg(test)]
fn test_timer_controller_slot()
-> &'static std::sync::Mutex<Option<std::sync::Arc<TestTimerController>>> {
    static SLOT: std::sync::OnceLock<
        std::sync::Mutex<Option<std::sync::Arc<TestTimerController>>>,
    > = std::sync::OnceLock::new();
    SLOT.get_or_init(|| std::sync::Mutex::new(None))
}

#[cfg(test)]
fn active_test_timer_controller() -> Option<std::sync::Arc<TestTimerController>> {
    test_timer_controller_slot().lock().unwrap().clone()
}

#[cfg(test)]
fn set_active_test_timer_controller(controller: Option<std::sync::Arc<TestTimerController>>) {
    *test_timer_controller_slot().lock().unwrap() = controller;
}

#[component]
pub fn ContentLoader(props: ContentLoaderProps) -> Element {
    let loader_state = use_hook(|| {
        std::rc::Rc::new(std::cell::RefCell::new(LoaderState {
            keep_visible: false,
            loading_generation: 0,
            previous_loading: false,
        }))
    });
    let mut rerender_tick = use_signal(|| 0_u64);
    let pending_timer =
        use_hook(|| std::rc::Rc::new(std::cell::RefCell::new(None::<HideLoaderTimer>)));
    let mut pending_timer_nonce = use_signal(|| 0_u64);

    let current_state = *loader_state.borrow();
    let (next_state, timer_to_start) =
        advance_loader_state(current_state, props.is_loading, props.min_loading_time);
    if next_state != current_state {
        *loader_state.borrow_mut() = next_state;
    }
    if let Some(timer) = timer_to_start {
        *pending_timer.borrow_mut() = Some(timer);
        pending_timer_nonce += 1;
    }

    use_effect(move || {
        let _ = pending_timer_nonce();

        if let Some(timer) = pending_timer.borrow_mut().take() {
            let loader_state = loader_state.clone();
            spawn(async move {
                loader_delay_future(timer.delay_ms).await;

                let current_state = *loader_state.borrow();
                let next_state = finish_hide_loader_timer(current_state, timer);
                if next_state != current_state {
                    *loader_state.borrow_mut() = next_state;
                    rerender_tick += 1;
                }
            });
        }
    });

    let _ = rerender_tick();
    let is_loader_visible = should_show_loader(LoaderVisibility {
        is_loading: props.is_loading,
        keep_visible: next_state.keep_visible,
    });

    rsx! {
        div {
            class: "content-loader {props.class}",
            if is_loader_visible {
                if let Some(loader) = &props.loader {
                    {loader.clone()}
                } else {
                    Loader { loader_type: LoaderType::Dots }
                }
            } else {
                {props.children}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn initial_loader_state() -> LoaderState {
        LoaderState {
            keep_visible: false,
            loading_generation: 0,
            previous_loading: false,
        }
    }

    #[test]
    fn loader_type_mapping_preserves_pulse() {
        let loader_type = loader_type_to_meteorite(LoaderType::Pulse);

        assert_eq!(loader_type, met_widgets::loader::LoaderType::Pulse);
    }

    #[test]
    fn loader_classes_include_type_and_extra_class() {
        let classes = loader_legacy_classes(LoaderType::Bars, "custom-loader");

        assert_eq!(classes, "loader loader-bars custom-loader");
    }

    #[test]
    fn loader_classes_omit_empty_optional_class() {
        let classes = loader_legacy_classes(LoaderType::Skeleton, "");

        assert_eq!(classes, "loader");
    }

    #[test]
    fn skeleton_classes_append_extra_class() {
        let classes = skeleton_loader_classes("custom-skeleton");

        assert_eq!(classes, "skeleton-loader custom-skeleton");
    }

    #[derive(Clone)]
    struct HarnessProps {
        controller: std::rc::Rc<std::cell::RefCell<Option<HarnessController>>>,
        min_loading_time: u64,
        loader_text: &'static str,
        content_text: &'static str,
    }

    #[derive(Clone, Copy)]
    struct HarnessController {
        is_loading: Signal<bool>,
        rerender_tick: Signal<u64>,
    }

    struct TestTimerControllerGuard {
        controller: std::sync::Arc<TestTimerController>,
    }

    impl TestTimerControllerGuard {
        fn install() -> Self {
            let controller = std::sync::Arc::new(TestTimerController::default());
            set_active_test_timer_controller(Some(controller.clone()));
            Self { controller }
        }

        fn pending_delays(&self) -> Vec<u32> {
            self.controller.pending_delays()
        }

        fn resolve_next(&self) {
            self.controller.resolve_next();
        }
    }

    impl Drop for TestTimerControllerGuard {
        fn drop(&mut self) {
            set_active_test_timer_controller(None);
        }
    }

    fn content_loader_harness(props: HarnessProps) -> Element {
        let is_loading = use_signal(|| false);
        let rerender_tick = use_signal(|| 0_u64);
        let _ = rerender_tick();

        if props.controller.borrow().is_none() {
            props.controller.replace(Some(HarnessController {
                is_loading,
                rerender_tick,
            }));
        }

        rsx! {
            ContentLoader {
                is_loading: is_loading(),
                min_loading_time: props.min_loading_time,
                loader: Some(rsx!(span { "{props.loader_text}" })),
                span { "{props.content_text}" }
            }
        }
    }

    fn set_loading(
        dom: &dioxus::dioxus_core::VirtualDom,
        controller: &std::rc::Rc<std::cell::RefCell<Option<HarnessController>>>,
        is_loading: bool,
    ) {
        let mut controller = controller.borrow().as_ref().copied().unwrap();
        dom.in_runtime(move || controller.is_loading.set(is_loading));
    }

    fn rerender_with_same_loading(
        dom: &dioxus::dioxus_core::VirtualDom,
        controller: &std::rc::Rc<std::cell::RefCell<Option<HarnessController>>>,
    ) {
        let mut rerender_tick = controller.borrow().as_ref().copied().unwrap().rerender_tick;
        dom.in_runtime(move || {
            rerender_tick += 1;
        });
    }

    fn mutations_contain_text(mutations: &dioxus::dioxus_core::Mutations, text: &str) -> bool {
        mutations.edits.iter().any(|edit| match edit {
            dioxus::dioxus_core::Mutation::CreateTextNode { value, .. }
            | dioxus::dioxus_core::Mutation::SetText { value, .. } => value == text,
            _ => false,
        })
    }

    async fn flush_vdom(
        dom: &mut dioxus::dioxus_core::VirtualDom,
    ) -> dioxus::dioxus_core::Mutations {
        match tokio::time::timeout(std::time::Duration::from_millis(50), dom.wait_for_work()).await
        {
            Ok(()) | Err(_) => {}
        }
        dom.render_immediate_to_vec()
    }

    #[test]
    fn content_loader_state_starts_timer_only_on_false_to_true_transition() {
        let state = initial_loader_state();

        let (state, timer) = advance_loader_state(state, false, 25);
        assert_eq!(state, initial_loader_state());
        assert_eq!(timer, None);

        let (state, timer) = advance_loader_state(state, true, 25);
        assert_eq!(
            state,
            LoaderState {
                keep_visible: true,
                loading_generation: 1,
                previous_loading: true,
            }
        );
        assert_eq!(
            timer,
            Some(HideLoaderTimer {
                loading_generation: 1,
                delay_ms: 25,
            })
        );

        let (state, timer) = advance_loader_state(state, true, 25);
        assert_eq!(
            state,
            LoaderState {
                keep_visible: true,
                loading_generation: 1,
                previous_loading: true,
            }
        );
        assert_eq!(timer, None);
    }

    #[test]
    fn content_loader_state_ignores_stale_timer_after_rerender_and_new_cycle() {
        let (state, first_timer) = advance_loader_state(initial_loader_state(), true, 40);
        let first_timer = first_timer.unwrap();

        let (state, rerender_timer) = advance_loader_state(state, true, 40);
        assert_eq!(rerender_timer, None);

        let (state, stop_timer) = advance_loader_state(state, false, 40);
        assert_eq!(stop_timer, None);
        assert!(should_show_loader(LoaderVisibility {
            is_loading: false,
            keep_visible: state.keep_visible,
        }));

        let (state, second_timer) = advance_loader_state(state, true, 40);
        let second_timer = second_timer.unwrap();
        assert_eq!(second_timer.loading_generation, 2);

        let state_after_stale_timer = finish_hide_loader_timer(state, first_timer);
        assert_eq!(state_after_stale_timer, state);
        assert!(should_show_loader(LoaderVisibility {
            is_loading: false,
            keep_visible: state_after_stale_timer.keep_visible,
        }));

        let (state_after_stop, stop_timer) =
            advance_loader_state(state_after_stale_timer, false, 40);
        assert_eq!(stop_timer, None);

        let final_state = finish_hide_loader_timer(state_after_stop, second_timer);
        assert!(!should_show_loader(LoaderVisibility {
            is_loading: false,
            keep_visible: final_state.keep_visible,
        }));
    }

    #[tokio::test(flavor = "current_thread")]
    async fn content_loader_component_keeps_loader_visible_across_rerenders_until_latest_timer() {
        let timer_controller = TestTimerControllerGuard::install();
        let controller = std::rc::Rc::new(std::cell::RefCell::new(None));
        let mut dom = dioxus::dioxus_core::VirtualDom::new_with_props(
            content_loader_harness,
            HarnessProps {
                controller: controller.clone(),
                min_loading_time: 40,
                loader_text: "loading",
                content_text: "content",
            },
        );

        let initial = dom.rebuild_to_vec();
        assert!(mutations_contain_text(&initial, "content"));

        set_loading(&dom, &controller, true);
        let first_cycle = dom.render_immediate_to_vec();
        assert!(mutations_contain_text(&first_cycle, "loading"));
        let _ = flush_vdom(&mut dom).await;
        assert_eq!(timer_controller.pending_delays(), vec![40]);

        rerender_with_same_loading(&dom, &controller);
        let same_loading_rerender = dom.render_immediate_to_vec();
        assert!(!mutations_contain_text(&same_loading_rerender, "content"));
        let _ = flush_vdom(&mut dom).await;
        assert_eq!(timer_controller.pending_delays(), vec![40]);

        set_loading(&dom, &controller, false);
        let hold_loader = dom.render_immediate_to_vec();
        assert!(!mutations_contain_text(&hold_loader, "content"));
        let _ = flush_vdom(&mut dom).await;

        set_loading(&dom, &controller, true);
        let second_cycle = dom.render_immediate_to_vec();
        assert!(!mutations_contain_text(&second_cycle, "content"));
        let _ = flush_vdom(&mut dom).await;
        assert_eq!(timer_controller.pending_delays(), vec![40, 40]);

        set_loading(&dom, &controller, false);
        let waiting_for_latest_timer = dom.render_immediate_to_vec();
        assert!(!mutations_contain_text(
            &waiting_for_latest_timer,
            "content"
        ));
        let _ = flush_vdom(&mut dom).await;

        timer_controller.resolve_next();
        let stale_timer = flush_vdom(&mut dom).await;
        assert!(!mutations_contain_text(&stale_timer, "content"));
        assert_eq!(timer_controller.pending_delays(), vec![40]);

        timer_controller.resolve_next();
        let latest_timer = flush_vdom(&mut dom).await;
        assert!(mutations_contain_text(&latest_timer, "content"));
    }

    #[test]
    fn loader_visibility_depends_on_loading_or_minimum_window() {
        assert!(should_show_loader(LoaderVisibility {
            is_loading: true,
            keep_visible: false,
        }));
        assert!(should_show_loader(LoaderVisibility {
            is_loading: false,
            keep_visible: true,
        }));
        assert!(!should_show_loader(LoaderVisibility {
            is_loading: false,
            keep_visible: false,
        }));
    }

    #[test]
    fn timeout_millis_clamps_large_durations() {
        assert_eq!(timeout_millis(25), 25);
        assert_eq!(timeout_millis(u64::MAX), u32::MAX);
    }
}
