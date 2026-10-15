/// Escape a string for safe interpolation into JavaScript.
/// Uses JSON encoding which handles quotes, backslashes, and control chars.
pub(crate) fn js_escape(value: &str) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "\"\"".to_owned())
}

/// Build a CSS attribute selector for `data-testid` with proper escaping.
///
/// Produces JS code that escapes backslashes and double-quotes in the
/// test ID before interpolating it into the CSS selector string.
pub(crate) fn testid_selector_js(id_var: &str) -> String {
    format!(r#"'[data-testid="' + {id_var}.replace(/\\/g, '\\\\').replace(/"/g, '\\"') + '"]'"#)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TestIdText<'a> {
    pub test_id: &'a str,
    pub needle: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TestIdAttributeExpectation<'a> {
    pub test_id: &'a str,
    pub attr: &'a str,
    pub expected: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TextClickTarget<'a> {
    pub selector: &'a str,
    pub text: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TestIdAttribute<'a> {
    pub test_id: &'a str,
    pub attr: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TestIdClass<'a> {
    pub test_id: &'a str,
    pub class: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct StorageEntry<'a> {
    pub key: &'a str,
    pub value: &'a str,
}

pub(crate) fn selector_exists_script(selector: &str) -> String {
    format!(
        "document.querySelectorAll({}).length > 0",
        js_escape(selector)
    )
}

pub(crate) fn selector_absent_script(selector: &str) -> String {
    format!(
        "document.querySelectorAll({}).length === 0",
        js_escape(selector)
    )
}

pub(crate) fn test_id_exists_script(test_id: &str) -> String {
    let id_json = js_escape(test_id);
    let sel = testid_selector_js("id");
    format!(
        r#"(() => {{
            const id = {id_json};
            return document.querySelector({sel}) !== null;
        }})()"#
    )
}

pub(crate) fn test_id_text_contains_script(target: TestIdText<'_>) -> String {
    let id_json = js_escape(target.test_id);
    let needle_json = js_escape(target.needle);
    let sel = testid_selector_js("id");
    format!(
        r#"(() => {{
            const id = {id_json};
            const el = document.querySelector({sel});
            return el && el.textContent && el.textContent.includes({needle_json});
        }})()"#
    )
}

pub(crate) fn test_id_attribute_equals_script(target: TestIdAttributeExpectation<'_>) -> String {
    let id_json = js_escape(target.test_id);
    let attr_json = js_escape(target.attr);
    let expected_json = js_escape(target.expected);
    let sel = testid_selector_js("id");
    format!(
        r#"(() => {{
            const id = {id_json};
            const el = document.querySelector({sel});
            return el && el.getAttribute({attr_json}) === {expected_json};
        }})()"#
    )
}

pub(crate) fn rect_by_test_id_script(test_id: &str) -> String {
    let id_json = js_escape(test_id);
    let sel = testid_selector_js("id");
    format!(
        r#"(() => {{
            const id = {id_json};
            const el = document.querySelector({sel});
            if (!el) return 'null';
            const r = el.getBoundingClientRect();
            return JSON.stringify({{x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height)}});
        }})()"#
    )
}

pub(crate) fn center_by_test_id_script(test_id: &str) -> String {
    let id_json = js_escape(test_id);
    let sel = testid_selector_js("id");
    format!(
        r#"(() => {{
            const id = {id_json};
            const el = document.querySelector({sel});
            if (!el || el.offsetParent === null) return 'null';
            const r = el.getBoundingClientRect();
            return JSON.stringify({{ x: Math.round(r.x + r.width / 2), y: Math.round(r.y + r.height / 2) }});
        }})()"#
    )
}

pub(crate) fn first_matching_center_script(selector: &str) -> String {
    let selector_json = js_escape(selector);
    format!(
        r#"(() => {{
            const el = document.querySelector({selector_json});
            if (!el) return 'null';
            const r = el.getBoundingClientRect();
            return JSON.stringify({{x: Math.round(r.x + r.width/2), y: Math.round(r.y + r.height/2)}});
        }})()"#
    )
}

pub(crate) fn click_target_by_text_script(target: TextClickTarget<'_>) -> String {
    let selector_json = js_escape(target.selector);
    let text_json = js_escape(target.text);
    format!(
        r#"(() => {{
            const sel = {selector_json};
            const target = {text_json};
            const els = document.querySelectorAll(sel);
            for (const el of els) {{
                if (el.textContent && el.textContent.trim() === target && el.offsetParent !== null) {{
                    const r = el.getBoundingClientRect();
                    return JSON.stringify({{ x: Math.round(r.x + r.width / 2), y: Math.round(r.y + r.height / 2) }});
                }}
            }}
            return 'null';
        }})()"#
    )
}

pub(crate) fn text_by_test_id_script(test_id: &str) -> String {
    let id_json = js_escape(test_id);
    let sel = testid_selector_js("id");
    format!(
        r#"(() => {{
            const id = {id_json};
            const el = document.querySelector({sel});
            if (!el) return JSON.stringify({{"found":false}});
            return JSON.stringify({{"found":true,"text":el.innerText || ""}});
        }})()"#
    )
}

pub(crate) fn visibility_by_test_id_script(test_id: &str) -> String {
    let id_json = js_escape(test_id);
    let sel = testid_selector_js("id");
    format!(
        r#"(() => {{
            const id = {id_json};
            const el = document.querySelector({sel});
            return el && el.offsetParent !== null;
        }})()"#
    )
}

pub(crate) fn element_count_script(selector: &str) -> String {
    format!("document.querySelectorAll({}).length", js_escape(selector))
}

pub(crate) fn attribute_by_test_id_script(target: TestIdAttribute<'_>) -> String {
    let id_json = js_escape(target.test_id);
    let attr_json = js_escape(target.attr);
    let sel = testid_selector_js("id");
    format!(
        r#"(() => {{
            const id = {id_json};
            const attr = {attr_json};
            const el = document.querySelector({sel});
            if (!el) return JSON.stringify({{"found":false}});
            const val = el.getAttribute(attr);
            return JSON.stringify({{"found":true,"value":val}});
        }})()"#
    )
}

pub(crate) fn has_class_script(target: TestIdClass<'_>) -> String {
    let id_json = js_escape(target.test_id);
    let class_json = js_escape(target.class);
    let sel = testid_selector_js("id");
    format!(
        r#"(() => {{
            const id = {id_json};
            const cls = {class_json};
            const el = document.querySelector({sel});
            if (!el) return JSON.stringify({{"found":false}});
            return JSON.stringify({{"found":true,"has":el.classList.contains(cls)}});
        }})()"#
    )
}

pub(crate) fn page_title_script() -> &'static str {
    "document.title"
}

pub(crate) fn active_element_tag_script() -> &'static str {
    "document.activeElement ? document.activeElement.tagName : 'null'"
}

pub(crate) const DATA_TABLE_TAB_TEST_ID: &str = "main-content-tab";
pub(crate) const DATA_TABLE_VISIBLE_TEST_ID: &str = "data-table";
pub(crate) const DATA_TABLES_VISIBLE_TEST_ID: &str = "data-tables";
pub(crate) const VIRTUAL_TABLE_VISIBLE_TEST_ID: &str = "virtual-table";
pub(crate) const DATA_TABLE_VIEW_ALREADY_VISIBLE: &str = "already-visible";
pub(crate) const DATA_TABLE_VIEW_ACTIVATION_CLICKED: &str = "clicked";
pub(crate) const DATA_TABLE_VIEW_ACTIVATION_MISSING: &str = "missing";

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "fallible shell and test helpers preserve structured failure evidence; assertions would replace required errors with panics"))]
pub(crate) fn data_table_visible_script() -> String {
    let data_table_id = js_escape(DATA_TABLE_VISIBLE_TEST_ID);
    let data_tables_id = js_escape(DATA_TABLES_VISIBLE_TEST_ID);
    let virtual_table_id = js_escape(VIRTUAL_TABLE_VISIBLE_TEST_ID);
    let visible_selector = testid_selector_js("id");
    format!(
        r#"(() => {{
            const visibleIds = [{data_table_id}, {data_tables_id}, {virtual_table_id}];
            const isVisible = (element) => {{
                const rect = element.getBoundingClientRect();
                const style = window.getComputedStyle(element);
                return rect.width > 0 && rect.height > 0 && style.display !== 'none' && style.visibility !== 'hidden';
            }};
            for (const id of visibleIds) {{
                const element = document.querySelector({visible_selector});
                if (element && isVisible(element)) return true;
            }}
            return false;
        }})()"#
    )
}
