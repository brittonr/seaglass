#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use hegel::generators::*;
use hegel::TestCase;
use seaglass_viewmodel::commands::shortcut_logic::*;

macro_rules! shortcut_input {
    ($key:expr, ctrl: $ctrl:expr, shift: $shift:expr, alt: $alt:expr $(,)?) => {
        ShortcutInput {
            key: $key,
            ctrl: $ctrl,
            shift: $shift,
            alt: $alt,
        }
    };
}

fn resolve_shortcut(input: ShortcutInput<'_>, shortcuts: &[ShortcutDef]) -> Option<ShortcutAction> {
    seaglass_viewmodel::commands::shortcut_logic::resolve_shortcut(input, shortcuts)
}

// ---------- resolve_shortcut properties ----------

#[hegel::test]
fn no_match_without_ctrl(tc: TestCase) {
    let shortcuts = default_shortcuts();
    let keys = vec!["z", "h", "d", "e", "l", "/", "?", "a", "b", "x", "1"];
    let key = tc.draw(sampled_from(keys));
    let is_shift_pressed = tc.draw(booleans());
    let is_alt_pressed = tc.draw(booleans());

    let resolved_action = resolve_shortcut(
        shortcut_input!(key, ctrl: false, shift: is_shift_pressed, alt: is_alt_pressed),
        &shortcuts,
    );

    assert!(
        resolved_action.is_none(),
        "should not match without ctrl: key={key}, shift={is_shift_pressed}, alt={is_alt_pressed}, got {resolved_action:?}"
    );
}

#[hegel::test]
fn deterministic(tc: TestCase) {
    let shortcuts = default_shortcuts();
    let keys = vec!["z", "h", "d", "e", "l", "/", "?", "x", "q"];
    let key = tc.draw(sampled_from(keys));
    let is_ctrl_pressed = tc.draw(booleans());
    let is_shift_pressed = tc.draw(booleans());
    let is_alt_pressed = tc.draw(booleans());

    let input = shortcut_input!(
        key,
        ctrl: is_ctrl_pressed,
        shift: is_shift_pressed,
        alt: is_alt_pressed,
    );
    let first_result = resolve_shortcut(input, &shortcuts);
    let second_result = resolve_shortcut(input, &shortcuts);

    assert_eq!(
        first_result, second_result,
        "same inputs should produce same output"
    );
}

#[hegel::test]
fn at_most_one_match(tc: TestCase) {
    let shortcuts = default_shortcuts();
    let keys = vec!["z", "h", "d", "e", "l", "/", "?"];
    let key = tc.draw(sampled_from(keys));
    let is_ctrl_pressed = tc.draw(booleans());
    let is_shift_pressed = tc.draw(booleans());
    let is_alt_pressed = tc.draw(booleans());

    let input = shortcut_input!(
        key,
        ctrl: is_ctrl_pressed,
        shift: is_shift_pressed,
        alt: is_alt_pressed,
    );
    let matches: Vec<_> = shortcuts
        .iter()
        .filter(|def| matches_shortcut(input, def))
        .collect();

    assert!(
        matches.len() <= 1,
        "key={key} ctrl={is_ctrl_pressed} shift={is_shift_pressed} alt={is_alt_pressed} matched {} shortcuts: {:?}",
        matches.len(),
        matches
            .iter()
            .map(|shortcut| shortcut.description)
            .collect::<Vec<_>>()
    );
}

#[hegel::test]
fn case_insensitive(tc: TestCase) {
    let shortcuts = default_shortcuts();
    let keys = vec!["z", "h", "d", "e", "l"];
    let key_lower = tc.draw(sampled_from(keys));
    let key_upper = key_lower.to_uppercase();
    let is_ctrl_pressed = tc.draw(booleans());
    let is_shift_pressed = tc.draw(booleans());
    let is_alt_pressed = tc.draw(booleans());

    let lower_result = resolve_shortcut(
        shortcut_input!(
            key_lower,
            ctrl: is_ctrl_pressed,
            shift: is_shift_pressed,
            alt: is_alt_pressed,
        ),
        &shortcuts,
    );
    let upper_result = resolve_shortcut(
        shortcut_input!(
            &key_upper,
            ctrl: is_ctrl_pressed,
            shift: is_shift_pressed,
            alt: is_alt_pressed,
        ),
        &shortcuts,
    );

    assert_eq!(
        lower_result, upper_result,
        "case should not matter: '{key_lower}' vs '{key_upper}'"
    );
}

// ---------- matches_shortcut properties ----------

#[hegel::test]
fn wrong_modifier_never_matches(tc: TestCase) {
    let shortcuts = default_shortcuts();
    assert!(
        !shortcuts.is_empty(),
        "default shortcuts should not be empty"
    );
    let cap = shortcuts.len().saturating_sub(1);
    let def_idx = tc.draw(integers::<usize>().min_value(0).max_value(cap));
    let def = &shortcuts[def_idx];

    // Flip exactly one modifier
    let flip = tc.draw(integers::<u8>().min_value(0).max_value(2));
    let (is_ctrl_pressed, is_shift_pressed, is_alt_pressed) = match flip {
        0 => (!def.ctrl, def.shift, def.alt),
        1 => (def.ctrl, !def.shift, def.alt),
        _ => (def.ctrl, def.shift, !def.alt),
    };

    let key = def.keys[0];
    let is_shortcut_match = matches_shortcut(
        shortcut_input!(
            key,
            ctrl: is_ctrl_pressed,
            shift: is_shift_pressed,
            alt: is_alt_pressed,
        ),
        def,
    );

    assert!(
        !is_shortcut_match,
        "flipping modifier {flip} should prevent match for {:?}",
        def.description
    );
}

#[hegel::test]
fn correct_key_and_modifiers_always_match(tc: TestCase) {
    let shortcuts = default_shortcuts();
    assert!(
        !shortcuts.is_empty(),
        "default shortcuts should not be empty"
    );
    let cap = shortcuts.len().saturating_sub(1);
    let def_idx = tc.draw(integers::<usize>().min_value(0).max_value(cap));
    let def = &shortcuts[def_idx];
    assert!(
        !def.keys.is_empty(),
        "shortcut should define at least one key"
    );
    let cap = def.keys.len().saturating_sub(1);

    let key_idx = tc.draw(integers::<usize>().min_value(0).max_value(cap));
    let key = def.keys[key_idx];

    let is_shortcut_match = matches_shortcut(
        shortcut_input!(key, ctrl: def.ctrl, shift: def.shift, alt: def.alt),
        def,
    );

    assert!(
        is_shortcut_match,
        "exact match should succeed for {:?} with key '{key}'",
        def.description
    );
}
