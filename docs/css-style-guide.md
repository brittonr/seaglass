# Seaglass CSS Style Guide

## Overview

Seaglass uses a layered CSS architecture with:
1. **Dynamic theme system** - CSS variables injected via ThemeProvider
2. **Utility-first approach** - Small, single-purpose classes
3. **Component classes** - Complex, reusable patterns
4. **Minimal inline styles** - Only for dynamic runtime values

## CSS Architecture

### File Structure
```
public/
├── styles.css          # Base styles, CSS variables, theme foundations
├── utilities.css       # Single-purpose utility classes
├── components.css      # Reusable component patterns
└── tailwind.css        # Tailwind CSS (if enabled)
```

### Theme System

The theme system is managed dynamically through Rust code:
- **Theme definitions**: `src/theme.ncl`
- **Theme provider**: `src/theme.rs` 
- **CSS variables**: Injected at runtime via ThemeProvider component

All color variables are defined in the theme system, NOT in CSS files.

## CSS Variable Reference

### Core Colors
```css
--color-primary         # Brand primary color (orange)
--color-secondary       # Secondary/neutral color
--color-background      # Main background
--color-text            # Primary text color
--color-text-secondary  # Muted text
--color-text-dim        # Very muted text
--color-border          # Default borders
--color-shadow          # Shadow color
```

### State Colors
```css
--color-success         # Success state
--color-warning         # Warning state
--color-error           # Error state
--color-info            # Info/accent state
```

### Background Variants
```css
--color-background-secondary   # Alternative background
--color-background-elevated    # Raised surfaces
--color-primary-bg            # Primary color background (light)
--color-success-bg            # Success background (light)
--color-error-bg              # Error background (light)
--color-warning-bg            # Warning background (light)
--color-info-bg               # Info background (light)
```

### Interactive States
```css
--color-hover              # Hover state
--color-active             # Active/pressed state
--color-panel              # Panel backgrounds
--color-input-bg           # Form input backgrounds
```

### Typography Scale
```css
--font-size-xs    # 0.75rem (12px)
--font-size-sm    # 0.875rem (14px)
--font-size-base  # 1rem (16px)
--font-size-lg    # 1.125rem (18px)
--font-size-xl    # 1.25rem (20px)
--font-size-2xl   # 1.5rem (24px)
--font-size-3xl   # 2rem (32px)
```

### Spacing Scale
```css
--spacing-xs   # 0.25rem (4px)
--spacing-sm   # 0.5rem (8px)
--spacing-md   # 1rem (16px)
--spacing-lg   # 1.5rem (24px)
--spacing-xl   # 2rem (32px)
--spacing-2xl  # 3rem (48px)
```

## Utility Classes

### Layout
```css
/* Display */
.block, .inline-block, .inline, .flex, .grid, .hidden

/* Flexbox */
.flex-row, .flex-col, .flex-wrap
.items-start, .items-center, .items-end
.justify-start, .justify-center, .justify-end, .justify-between
.flex-1, .flex-grow, .flex-shrink-0

/* Sizing */
.w-full, .h-full, .min-w-100

/* Gaps */
.gap-xs, .gap-sm, .gap-md, .gap-lg, .gap-xl
```

### Spacing
```css
/* Padding */
.p-0, .p-xs, .p-sm, .p-md, .p-lg, .p-xl
.px-*, .py-*, .pt-*, .pb-*, .pl-*, .pr-*

/* Margin */
.m-0, .m-auto, .m-xs, .m-sm, .m-md, .m-lg
.mx-*, .my-*, .mt-*, .mb-*, .ml-*, .mr-*
```

### Typography
```css
/* Font Size */
.text-xs, .text-sm, .text-base, .text-lg, .text-xl, .text-2xl, .text-3xl

/* Font Weight */
.font-normal, .font-medium, .font-semibold, .font-bold

/* Text Color */
.text-primary, .text-secondary, .text-dim
.text-error, .text-success, .text-warning, .text-info

/* Alignment */
.text-left, .text-center, .text-right
```

### Backgrounds
```css
.bg-primary, .bg-secondary, .bg-panel
.bg-error, .bg-success, .bg-warning
.bg-info, .bg-error-light, .bg-success-light, .bg-warning-light
.bg-gradient-primary
```

### Borders
```css
.border, .border-heavy, .border-none
.border-t, .border-r, .border-b, .border-l
.rounded, .rounded-sm, .rounded-lg
```

## Component Classes

### Buttons
```css
.btn              # Base button
.btn-primary      # Primary action
.btn-secondary    # Secondary action
.btn-ghost        # Minimal style
.btn-icon         # Icon-only button
.btn-apply        # Apply/submit button
.btn-cancel       # Cancel button
```

### Forms
```css
.form-label       # Label styling
.form-input       # Text input
.form-select      # Select dropdown
.form-textarea    # Textarea
.form-textarea-small   # Smaller textarea
.form-textarea-large   # Large code textarea

.input-row        # Form row layout
.form-label-inline # Inline label (min-width: 100px)
```

### Modals
```css
.modal            # Modal overlay
.modal-content    # Modal container
.modal-header     # Modal header
.modal-body       # Modal body
.modal-footer     # Modal footer

.modal-small      # 500px width
.modal-medium     # 600px width
.modal-large      # 90vw, max 1000px
.modal-xlarge     # 90vw, max 1200px
```

### Cards & Panels
```css
.card             # Basic card
.card-header      # Card header
.card-body        # Card content
.panel            # Panel container
```

### Tables
```css
.table            # Base table
.table-header     # Table header row
.table-cell       # Table cell
.table-row-hover  # Hoverable row
```

### Status & Feedback
```css
.badge            # Status badge
.alert            # Alert message
.tooltip          # Tooltip container
.status-label     # Status text
.help-text        # Helper text
```

### Icons
```css
.icon-large       # 3em
.icon-xlarge      # 4em  
.icon-huge        # 6em
```

## Usage Guidelines

### 1. Preference Order

When styling elements, follow this order:
1. **Utility classes** for single properties
2. **Component classes** for complex patterns  
3. **Inline styles** ONLY for dynamic values

```rust
// ✅ Good - utilities for simple styles
div { class: "flex gap-sm p-md text-primary" }

// ✅ Good - component class for complex pattern
button { class: "btn btn-primary" }

// ✅ Good - inline for dynamic value
div { style: "width: {calculated_width}px;" }

// ❌ Bad - inline for static styles
div { style: "display: flex; gap: 8px; padding: 16px;" }
```

### 2. Common Patterns

#### Form Row Pattern
```rust
// Instead of inline styles
div { 
    class: "input-row",
    label { class: "form-label-inline", "Label:" }
    input { class: "form-input flex-grow" }
}
```

#### Modal Pattern
```rust
div { 
    class: "modal flex items-center justify-center",
    div { 
        class: "modal-content modal-large",
        // content
    }
}
```

#### Status Message Pattern
```rust
div { 
    class: "px-lg py-sm border-t",
    class: if success { "bg-success-light text-success" } else { "bg-error-light text-error" },
    "{message}"
}
```

### 3. Dynamic Styles

Use inline styles ONLY for:
- Calculated dimensions
- Dynamic positions
- Runtime color values
- Complex gradients
- Grid templates with specific values

```rust
// ✅ Acceptable inline styles
style: "width: {node_width}px;"
style: "transform: translate({x}px, {y}px);"
style: "background-color: {dynamic_color};"
style: "grid-template-columns: repeat(auto-fill, minmax({min_width}px, 1fr));"
```

## Migration Checklist

When refactoring inline styles:

1. **Check if utility exists** - Use existing utility classes
2. **Check if pattern repeats** - Create component class if used 3+ times
3. **Keep dynamic values inline** - Don't try to abstract runtime calculations
4. **Test both themes** - Ensure styles work in light and dark modes
5. **Verify responsive behavior** - Check different screen sizes

## Adding New Styles

### Adding Utilities
Add to `utilities.css` following naming conventions:
```css
.property-value { property: value; }
.text-xl { font-size: var(--font-size-xl); }
.mt-lg { margin-top: var(--spacing-lg); }
```

### Adding Components
Add to `components.css` with clear documentation:
```css
/* Card Component
   ========================================================================== */
.card {
    /* Component styles */
}
```

### Adding Variables
1. Add to `theme.ncl` for both light/dark themes
2. Add to `theme.rs` ThemeProvider
3. Document in this guide

## Don'ts

- **Don't** define colors in CSS files - use theme system
- **Don't** use pixel values - use spacing/font-size variables  
- **Don't** create one-off utility classes
- **Don't** nest selectors deeply
- **Don't** use !important
- **Don't** mix utility and component patterns in one class

## Examples

### Before (Inline Styles)
```rust
div {
    style: "display: flex; gap: 8px; align-items: center; margin-bottom: 8px;",
    label { 
        style: "min-width: 100px; font-size: 13px;",
        "Name:"
    }
    input {
        style: "flex-grow: 1; padding: 8px; border: 1px solid var(--color-border);",
    }
}
```

### After (Using Classes)
```rust
div {
    class: "input-row",
    label { class: "form-label-inline", "Name:" }
    input { class: "form-input flex-grow" }
}
```

This approach:
- Reduces code duplication
- Improves maintainability
- Ensures consistency
- Makes theme changes easier
- Improves performance