use dioxus::prelude::*;

mod timing;

const LOADER_DOT_CLASS: &str = "loader-dot";
const LOADER_BAR_CLASS: &str = "loader-bar";
const PULSE_RING_CLASS: &str = "pulse-ring";
const SKELETON_AVATAR_CLASS: &str = "skeleton-avatar";
const SKELETON_CONTENT_CLASS: &str = "skeleton-content";
const SKELETON_LINE_CLASS: &str = "skeleton-line";

/// Closed loader animations mapped to Meteorite widget variants.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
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
        std::rc::Rc::new(std::cell::RefCell::new(timing::LoaderState {
            keep_visible: false,
            loading_generation: 0,
            previous_loading: false,
        }))
    });
    let mut rerender_tick = use_signal(|| 0_u64);
    let pending_timer =
        use_hook(|| std::rc::Rc::new(std::cell::RefCell::new(None::<timing::HideLoaderTimer>)));
    let mut pending_timer_nonce = use_signal(|| 0_u64);

    let current_state = *loader_state.borrow();
    let (next_state, timer_to_start) =
        timing::advance_loader_state(current_state, props.is_loading, props.min_loading_time);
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
                timing::loader_delay_future(timer.delay_ms).await;

                let current_state = *loader_state.borrow();
                let next_state = timing::finish_hide_loader_timer(current_state, timer);
                if next_state != current_state {
                    *loader_state.borrow_mut() = next_state;
                    rerender_tick += 1;
                }
            });
        }
    });

    let _ = rerender_tick();
    let is_loader_visible = timing::should_show_loader(timing::LoaderVisibility {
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
mod tests;
