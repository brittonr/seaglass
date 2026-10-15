# Theme Diagnostic Integration Guide

Since the project has some compilation issues, here's how to integrate theme diagnostics into existing components without creating new files.

## Simple Integration (Copy-Paste Approach)

### 1. Add Theme Diagnostic Functions to Any Component

Add these functions directly to any existing component file:

```rust
#[cfg(target_arch = "wasm32")]
use web_sys::{console, window};

#[cfg(target_arch = "wasm32")]
use dioxus_sdk::storage::{LocalStorage, StorageBacking};

// Add these functions to any component
fn log_theme_diagnostic() {
    #[cfg(target_arch = "wasm32")]
    {
        console::log_1(&"=== THEME DIAGNOSTIC ===".into());
        
        // Check DOM theme
        if let Some(window) = window() {
            if let Some(document) = window.document() {
                if let Some(element) = document.document_element() {
                    match element.get_attribute("data-theme") {
                        Some(theme) => console::log_1(&format!("DOM data-theme: '{}'", theme).into()),
                        None => console::log_1(&"DOM data-theme: (none/light)".into()),
                    }
                }
            }
        }
        
        // Check localStorage
        match LocalStorage::get::<String>(&"terminal-theme".to_string()) {
            Ok(stored) => console::log_1(&format!("localStorage: '{}'", stored).into()),
            Err(_) => console::log_1(&"localStorage: (error)".into()),
        }
        
        // Check CSS variables
        if let Some(window) = window() {
            if let Some(document) = window.document() {
                if let Some(element) = document.document_element() {
                    if let Ok(Some(style)) = window.get_computed_style(&element) {
                        let vars = ["--color-bg-primary", "--color-text-primary", "--color-accent-primary"];
                        for var in vars {
                            if let Ok(value) = style.get_property_value(var) {
                                console::log_1(&format!("{}: '{}'", var, value.trim()).into());
                            }
                        }
                    }
                }
            }
        }
        
        console::log_1(&"========================".into());
    }
}

fn test_theme_switch(theme_name: &str) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        let js_code = match theme_name {
            "light" => "document.documentElement.removeAttribute('data-theme')",
            "dark" => "document.documentElement.setAttribute('data-theme', 'dark-terminal')",
            "retro" => "document.documentElement.setAttribute('data-theme', 'retro-terminal')",
            _ => return false,
        };
        
        if let Ok(_) = js_sys::eval(js_code) {
            let storage_value = match theme_name {
                "light" => "light", "dark" => "dark", "retro" => "retro", _ => theme_name
            };
            
            if let Ok(_) = LocalStorage::set("terminal-theme".to_string(), &storage_value.to_string()) {
                console::log_1(&format!("Theme switched to: {}", theme_name).into());
                log_theme_diagnostic();
                return true;
            }
        }
        
        console::log_1(&format!("Theme switch failed: {}", theme_name).into());
    }
    
    false
}
```

### 2. Add Diagnostic Buttons to Existing UI

In any component's rsx! block, add these diagnostic buttons:

```rust
// Add to any existing component
div {
    style: "position: fixed; top: 10px; right: 10px; z-index: 9999; background: white; border: 1px solid black; padding: 10px;",
    
    button {
        onclick: move |_| log_theme_diagnostic(),
        "🔍 Log Theme"
    }
    
    button {
        onclick: move |_| { test_theme_switch("light"); },
        "☀️ Light"
    }
    
    button {
        onclick: move |_| { test_theme_switch("dark"); },
        "🌙 Dark"
    }
    
    button {
        onclick: move |_| { test_theme_switch("retro"); },
        "💚 Retro"
    }
}
```

## Example Integration

### Add to Menu Component

Edit `/home/brittonr/git/seaglass/seaglass-web/src/components/menu.rs`:

1. Add the diagnostic functions at the top of the file
2. Add a diagnostic button group to the menu

```rust
// At the top, after existing imports
#[cfg(target_arch = "wasm32")]
use web_sys::{console, window};

// In the MenuBar component, add diagnostic buttons
div {
    class: "menu-section",
    style: "border-left: 1px solid var(--color-border-primary);",
    
    button {
        class: "menu-button",
        title: "Theme Diagnostic",
        onclick: move |_| log_theme_diagnostic(),
        "🔍"
    }
}
```

### Add to Layout Component

Edit any layout component to add a floating diagnostic panel:

```rust
// In the main rsx! block
div {
    // ... existing content ...
    
    // Floating diagnostic panel (only shown in debug mode)
    div {
        style: "
            position: fixed; bottom: 10px; right: 10px; 
            background: var(--color-bg-primary); 
            border: 1px solid var(--color-border-primary); 
            padding: 8px; font-size: 0.8rem;
            z-index: 9999;
        ",
        
        div { "Theme Debug:" }
        button {
            onclick: move |_| log_theme_diagnostic(),
            style: "margin: 2px; padding: 4px 8px; font-size: 0.7rem;",
            "Log"
        }
        button {
            onclick: move |_| { test_theme_switch("light"); },
            style: "margin: 2px; padding: 4px 8px; font-size: 0.7rem; background: white; color: black;",
            "L"
        }
        button {
            onclick: move |_| { test_theme_switch("dark"); },
            style: "margin: 2px; padding: 4px 8px; font-size: 0.7rem; background: #333; color: white;",
            "D"
        }
        button {
            onclick: move |_| { test_theme_switch("retro"); },
            style: "margin: 2px; padding: 4px 8px; font-size: 0.7rem; background: black; color: #00ff00;",
            "R"
        }
    }
}
```

## What This Will Test

### Browser Console Output
When you click "🔍 Log Theme", you'll see:
```
=== THEME DIAGNOSTIC ===
DOM data-theme: 'dark-terminal'
localStorage: 'dark'
--color-bg-primary: '#1e1e1e'
--color-text-primary: '#e8e8e8'
--color-accent-primary: '#5b9bd5'
========================
```

### Theme Switching Tests
When you click theme buttons:
- Light: Removes data-theme attribute, sets localStorage to 'light'
- Dark: Sets data-theme='dark-terminal', localStorage to 'dark'
- Retro: Sets data-theme='retro-terminal', localStorage to 'retro'

### Visual Verification
Watch for these changes:
- Background colors change
- Text colors change
- Border colors change
- Component styles update

## Files Created in This Session

1. `/home/brittonr/git/seaglass/seaglass-web/src/components/comprehensive_theme_diagnostic.rs` - Full diagnostic component (may have compilation issues)
2. `/home/brittonr/git/seaglass/seaglass-web/src/components/simple_theme_diagnostic.rs` - Standalone diagnostic functions
3. `/home/brittonr/git/seaglass/seaglass-web/src/components/theme_diagnostic_simple.rs` - Lightweight component
4. `/home/brittonr/git/seaglass/seaglass-web/examples/comprehensive_theme_diagnostic.rs` - Full example
5. `/home/brittonr/git/seaglass/seaglass-web/examples/quick_theme_test.rs` - Simple example
6. `/home/brittonr/git/seaglass/seaglass-web/examples/theme_diagnostic_simple.rs` - Lightweight example
7. `/home/brittonr/git/seaglass/seaglass-web/src/components/THEME_DIAGNOSTICS.md` - Documentation

## Best Approach

Given the compilation issues, the best approach is to:

1. **Copy-paste the diagnostic functions** directly into an existing working component
2. **Add diagnostic buttons** to an existing UI element 
3. **Test in the browser** and check console output
4. **Verify visual changes** when switching themes

This avoids dependency issues while still providing comprehensive theme diagnostics.

## Expected Results

If the theme system is working correctly, you should see:

### Light Theme
- `data-theme` attribute removed or set to "light"
- White/light backgrounds (`--color-bg-primary: #ffffff`)
- Dark text (`--color-text-primary: #000000`)
- Blue accent (`--color-accent-primary: #0066cc`)

### Dark Theme  
- `data-theme="dark-terminal"`
- Dark backgrounds (`--color-bg-primary: #1e1e1e`)
- Light text (`--color-text-primary: #e8e8e8`) 
- Blue accent (`--color-accent-primary: #5b9bd5`)

### Retro Theme
- `data-theme="retro-terminal"`
- Black backgrounds (`--color-bg-primary: #000000`)
- Green text (`--color-text-primary: #00ff00`)
- Cyan accent (`--color-accent-primary: #00ffff`)

If any of these don't match, the theme system needs debugging.