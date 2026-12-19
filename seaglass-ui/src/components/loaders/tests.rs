//! Loader presentation and minimum-display-time behavior.

use super::*;
use super::timing::*;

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
    assert_eq!(timeout_millis(u64::from(u32::MAX)), u32::MAX);
    assert_eq!(timeout_millis(u64::from(u32::MAX).saturating_add(1)), u32::MAX);
    assert_eq!(timeout_millis(u64::MAX), u32::MAX);
}
