pub(crate) fn data_table_view_activation_script() -> String {
    let tab_id = js_escape(DATA_TABLE_TAB_TEST_ID);
    let already_visible = js_escape(DATA_TABLE_VIEW_ALREADY_VISIBLE);
    let clicked = js_escape(DATA_TABLE_VIEW_ACTIVATION_CLICKED);
    let missing = js_escape(DATA_TABLE_VIEW_ACTIVATION_MISSING);
    let visible_script = data_table_visible_script();
    let tab_selector = testid_selector_js("tabId");
    format!(
        r#"(() => {{
            const isDataTableVisible = () => Boolean({visible_script});
            if (isDataTableVisible()) return {already_visible};
            const tabId = {tab_id};
            const tab = document.querySelector({tab_selector});
            if (!tab) return {missing};
            tab.click();
            return {clicked};
        }})()"#
    )
}

pub(crate) fn app_idle_state_script() -> &'static str {
    r#"(() => {
        const namespace = window.__SEAGLASS_TEST__;
        if (!namespace || typeof namespace.idleState !== 'function') {
            return JSON.stringify({found:false,error:'missing app idle test hook'});
        }
        const state = namespace.idleState();
        return JSON.stringify({found:true,state});
    })()"#
}

pub(crate) fn app_state_reset_script() -> &'static str {
    r#"(() => {
        const namespace = window.__SEAGLASS_TEST__;
        if (!namespace || typeof namespace.resetState !== 'function') {
            return JSON.stringify({found:false,error:'missing app state reset test hook'});
        }
        try {
            const state = namespace.resetState();
            return JSON.stringify({found:true,state});
        } catch (error) {
            return JSON.stringify({found:false,error:String(error)});
        }
    })()"#
}

pub(crate) fn app_state_snapshot_script() -> &'static str {
    r#"(() => {
        const namespace = window.__SEAGLASS_TEST__;
        if (!namespace || typeof namespace.appState !== 'function') {
            return JSON.stringify({found:false,error:'missing app state test hook'});
        }
        try {
            const state = namespace.appState();
            return JSON.stringify({found:true,state});
        } catch (error) {
            return JSON.stringify({found:false,error:String(error)});
        }
    })()"#
}

pub(crate) fn app_readiness_snapshot_script() -> &'static str {
    r#"(() => {
        const namespace = window.__SEAGLASS_TEST__;
        if (!namespace || typeof namespace.readinessState !== 'function') {
            return JSON.stringify({found:false,error:'missing app readiness test hook'});
        }
        try {
            const state = namespace.readinessState();
            return JSON.stringify({found:true,state});
        } catch (error) {
            return JSON.stringify({found:false,error:String(error)});
        }
    })()"#
}

pub(crate) fn input_value_by_test_id_script(test_id: &str) -> String {
    let id_json = js_escape(test_id);
    let sel = testid_selector_js("id");
    format!(
        r#"(() => {{
            const id = {id_json};
            const wrapper = document.querySelector({sel});
            if (!wrapper) return JSON.stringify({{"found":false}});
            const input = wrapper.querySelector('input');
            if (!input) return JSON.stringify({{"found":true,"value":null}});
            return JSON.stringify({{"found":true,"value":input.value}});
        }})()"#
    )
}

pub(crate) fn scroll_into_view_by_test_id_script(test_id: &str) -> String {
    let id_json = js_escape(test_id);
    let sel = testid_selector_js("id");
    format!(
        r#"(() => {{
            const id = {id_json};
            const el = document.querySelector({sel});
            if (el) el.scrollIntoView({{block: 'center'}});
            return el ? 'ok' : 'missing';
        }})()"#
    )
}

pub(crate) fn clear_browser_storage_script() -> &'static str {
    "localStorage.clear(); sessionStorage.clear();"
}

pub(crate) fn local_storage_set_item_script(entry: StorageEntry<'_>) -> String {
    format!(
        "localStorage.setItem({}, {})",
        js_escape(entry.key),
        js_escape(entry.value)
    )
}

#[cfg(test)]
mod tests;
