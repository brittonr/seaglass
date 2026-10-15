# Theme Diagnostics Guide

This document explains the comprehensive theme diagnostic tools available in Seaglass Web.

## Overview

The theme diagnostic system provides multiple levels of theme verification to help debug theme switching issues:

1. **Comprehensive Theme Diagnostic Component** - Full-featured visual diagnostic panel
2. **Simple Theme Diagnostic Functions** - Standalone functions for quick debugging
3. **Existing Theme Debug Panel** - Original diagnostic component

## Files

- `comprehensive_theme_diagnostic.rs` - Main diagnostic component with visual interface
- `simple_theme_diagnostic.rs` - Standalone diagnostic functions
- `theme_debug.rs` - Original theme debug panel
- Examples:
  - `examples/comprehensive_theme_diagnostic.rs` - Full featured example
  - `examples/quick_theme_test.rs` - Simple integration example
  - `examples/theme_switching_diagnostic.rs` - Original diagnostic example

## Quick Start

### For Quick Debugging

Add to any component:

```rust
use seaglass_web::components::simple_theme_diagnostic::*;

// In your component or event handler:
log_theme_diagnostic();              // Log current state to console
verify_theme_system();               // Run comprehensive checks
test_theme_switch("dark");           // Test theme switching
```

### For Visual Diagnostics

Add the comprehensive diagnostic component:

```rust
use seaglass_web::components::comprehensive_theme_diagnostic::ComprehensiveThemeDiagnostic;

// In your rsx!:
ComprehensiveThemeDiagnostic {}
```

## Diagnostic Functions

### `log_theme_diagnostic()`
- Logs current DOM data-theme attribute
- Shows localStorage theme value
- Displays key CSS variable values
- Output goes to browser console

### `test_theme_switch(theme_name: &str)`
- Tests switching to "light", "dark", or "retro" theme
- Updates DOM attribute and localStorage
- Returns true if successful
- Logs detailed execution steps

### `get_css_variables_string()`
- Returns formatted string of current CSS variable values
- Useful for display in UI or logging

### `is_theme_css_loaded()`
- Checks if theme CSS file is properly loaded
- Returns true if CSS variables are available

### `get_current_theme()`
- Returns current theme from DOM data-theme attribute
- Returns "light" for no attribute, "unknown" if unavailable

### `verify_theme_system()`
- Comprehensive check of all theme system components
- Tests DOM access, CSS loading, localStorage, JavaScript execution
- Returns true if all checks pass
- Logs detailed results to console

## Comprehensive Diagnostic Component

The `ComprehensiveThemeDiagnostic` component provides:

- **Real-time monitoring** - Continuous theme state updates
- **Visual CSS variable display** - Live CSS variable values
- **Theme switching tests** - Built-in theme switch buttons
- **Detailed logging** - Timestamped diagnostic logs with levels
- **State verification** - DOM, localStorage, and computed style checks

Features:
- Fixed position diagnostic panel (right side of screen)
- Auto-refresh monitoring mode
- Theme switch testing buttons
- CSS variable value display
- Diagnostic log history with timestamps
- Test element showing theme application

## What Each Tool Checks

### DOM Level
- `document.documentElement.getAttribute('data-theme')`
- Verifies theme attribute is properly set/removed

### CSS Level
- `window.getComputedStyle()` for CSS variable values
- Confirms CSS files are loaded and parsed
- Shows actual computed values for theme variables

### Storage Level
- localStorage 'terminal-theme' value
- Persistence across browser sessions

### JavaScript Level
- `js_sys::eval()` execution for theme switching
- DOM manipulation capabilities
- Error handling for failed operations

### Visual Level
- Test elements using theme CSS classes
- Computed style verification
- Real-time visual feedback

## Integration Examples

### Add to Existing Component
```rust
#[component]
fn MyComponent() -> Element {
    rsx! {
        div {
            // Your existing content
            
            button {
                onclick: move |_| {
                    log_theme_diagnostic();
                    verify_theme_system();
                },
                "Debug Theme"
            }
        }
    }
}
```

### Add Comprehensive Panel
```rust
#[component]
fn App() -> Element {
    rsx! {
        div {
            // Your app content
            
            // Add diagnostic panel (appears fixed on right side)
            ComprehensiveThemeDiagnostic {}
        }
    }
}
```

## Browser Console Output

All diagnostic functions log to browser console with prefixes:
- `🎨 THEME-DIAG` - Comprehensive diagnostic logs
- `📍` - DOM attribute status
- `💾` - localStorage operations
- `✅` - Successful operations
- `❌` - Failed operations
- `⚠️` - Warnings
- `🔍` - Verification checks

## Troubleshooting

### CSS Variables Not Found
- Check if terminal-theme.css is loaded
- Verify CSS file path in HTML
- Ensure CSS selectors match data-theme values

### Theme Switch Not Working
- Check browser console for JavaScript errors
- Verify `js_sys::eval()` is executing
- Confirm DOM element access is available

### localStorage Issues
- Check browser privacy settings
- Verify localStorage quota
- Test in different browser environments

### Visual Changes Not Appearing
- Confirm CSS variables are being used in components
- Check CSS selector specificity
- Verify theme CSS is loaded after component CSS

## Performance Notes

- Comprehensive diagnostic has continuous monitoring mode (optional)
- Simple functions are lightweight for production debugging
- All WASM-specific code is conditionally compiled
- Console logging can be disabled in production builds