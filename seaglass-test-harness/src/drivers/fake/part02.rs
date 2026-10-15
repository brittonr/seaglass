#[async_trait::async_trait]
impl crate::driver::BrowserDriver for MockDriver {
    async fn create_tab(&self, url: &str) -> Result<crate::driver::TabId, crate::driver::DriverError> {
        let mut state = self.lock_state();
        Self::check_error(&state)?;
        state.tabs_created += 1;
        state.recorded_created_urls.push(url.to_owned());
        Ok(crate::driver::TabId(format!("mock-{}", state.tabs_created)))
    }

    async fn navigate(&self, _tab: &crate::driver::TabId, url: &str) -> Result<(), crate::driver::DriverError> {
        let mut state = self.lock_state();
        Self::check_error(&state)?;
        state.recorded_navigations.push(url.to_owned());
        Ok(())
    }

    async fn click(&self, _tab: &crate::driver::TabId, x: u32, y: u32) -> Result<(), crate::driver::DriverError> {
        let mut state = self.lock_state();
        Self::check_error(&state)?;
        state.recorded_clicks.push((x, y));
        Ok(())
    }

    async fn type_text(&self, _tab: &crate::driver::TabId, text: &str) -> Result<(), crate::driver::DriverError> {
        let mut state = self.lock_state();
        Self::check_error(&state)?;
        state.recorded_typed.push(text.to_owned());
        Ok(())
    }

    async fn press_key(&self, _tab: &crate::driver::TabId, key: &str) -> Result<(), crate::driver::DriverError> {
        let mut state = self.lock_state();
        Self::check_error(&state)?;
        state.recorded_keys.push(key.to_owned());
        Ok(())
    }

    async fn fill_text_by_test_id(
        &self,
        _tab: &crate::driver::TabId,
        test_id: &str,
        text: &str,
    ) -> Result<bool, crate::driver::DriverError> {
        let mut state = self.lock_state();
        Self::check_error(&state)?;
        if !state.fast_fill_supported {
            return Ok(false);
        }
        state
            .recorded_fast_fills
            .push((test_id.to_owned(), text.to_owned()));
        Ok(true)
    }

    async fn scroll(&self, _tab: &crate::driver::TabId, x: u32, y: u32, delta_y: i32) -> Result<(), crate::driver::DriverError> {
        let mut state = self.lock_state();
        Self::check_error(&state)?;
        state.recorded_scrolls.push((x, y, delta_y));
        Ok(())
    }

    async fn screenshot(&self, _tab: &crate::driver::TabId) -> Result<Vec<u8>, crate::driver::DriverError> {
        let state = self.lock_state();
        Self::check_error(&state)?;
        Ok(state.screenshot_png.clone())
    }

    async fn text(&self, _tab: &crate::driver::TabId, selector: Option<&str>) -> Result<String, crate::driver::DriverError> {
        let state = self.lock_state();
        Self::check_error(&state)?;
        if let Some(sel) = selector {
            if let Some(text) = state.selector_texts.get(sel) {
                return Ok(text.clone());
            }
        }
        Ok(state.page_text.clone())
    }

    async fn exec_js(&self, _tab: &crate::driver::TabId, script: &str) -> Result<String, crate::driver::DriverError> {
        let mut state = self.lock_state();
        Self::check_error(&state)?;
        state.recorded_scripts.push(script.to_owned());
        if let Some(result) = state.script_results.get(script) {
            return Ok(result.clone());
        }
        Ok(state.js_results.pop_front().unwrap_or_default())
    }

    async fn close_tab(&self, tab: &crate::driver::TabId) -> Result<(), crate::driver::DriverError> {
        let mut state = self.lock_state();
        // close_tab is idempotent — no error check
        state.tabs_closed.push(tab.0.clone());
        Ok(())
    }

    async fn mouse_down(&self, _tab: &crate::driver::TabId, x: u32, y: u32) -> Result<(), crate::driver::DriverError> {
        let mut state = self.lock_state();
        Self::check_error(&state)?;
        state.recorded_mouse_downs.push((x, y));
        Ok(())
    }

    async fn mouse_move(&self, _tab: &crate::driver::TabId, x: u32, y: u32) -> Result<(), crate::driver::DriverError> {
        let mut state = self.lock_state();
        Self::check_error(&state)?;
        state.recorded_mouse_moves.push((x, y));
        Ok(())
    }

    async fn mouse_up(&self, _tab: &crate::driver::TabId, x: u32, y: u32) -> Result<(), crate::driver::DriverError> {
        let mut state = self.lock_state();
        Self::check_error(&state)?;
        state.recorded_mouse_ups.push((x, y));
        Ok(())
    }

    async fn console_logs(&self, _tab: &crate::driver::TabId) -> Result<Vec<crate::driver::ConsoleEntry>, crate::driver::DriverError> {
        let mut state = self.lock_state();
        Self::check_error(&state)?;
        let logs: Vec<crate::driver::ConsoleEntry> = state.console_logs.drain(..).collect();
        Ok(logs)
    }
}

#[cfg(test)]
mod tests;
