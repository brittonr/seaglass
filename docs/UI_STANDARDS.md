# Seaglass UI Standards

## Overview

This document outlines the UI standards and patterns for the Seaglass application. Following these guidelines ensures consistency, maintainability, and a cohesive user experience.

## Design System

### Typography

**Font Stack:**
- Primary: `JetBrains Mono`
- Fallback: `Space Mono`, `Courier New`, `monospace`

**Font Sizes:**
```css
--font-size-xs: 0.75rem;   /* 12px - Small labels, hints */
--font-size-sm: 0.875rem;  /* 14px - Body text, default */
--font-size-base: 1rem;    /* 16px - Emphasized body */
--font-size-lg: 1.125rem;  /* 18px - Section headers */
--font-size-xl: 1.25rem;   /* 20px - Page headers */
--font-size-2xl: 1.5rem;   /* 24px - Major headers */
--font-size-3xl: 2rem;     /* 32px - Hero text */
```

### Color System

**Semantic Colors:**
- `--color-primary`: Main brand color (actions, focus)
- `--color-secondary`: Supporting UI elements
- `--color-success`: Positive actions/states
- `--color-warning`: Caution states
- `--color-error`: Error states/destructive actions
- `--color-info`: Informational states

**Background Colors:**
- `--color-background`: Main background
- `--color-background-elevated`: Raised surfaces (modals, cards)
- `--color-background-secondary`: Alternate sections

### Spacing

**Spacing Scale:**
```css
--spacing-xs: 0.25rem;   /* 4px */
--spacing-sm: 0.5rem;    /* 8px */
--spacing-md: 1rem;      /* 16px */
--spacing-lg: 1.5rem;    /* 24px */
--spacing-xl: 2rem;      /* 32px */
--spacing-2xl: 3rem;     /* 48px */
```

### Borders & Shadows

**Border Styles:**
- Default: `2px solid var(--color-border)`
- Heavy: `3px solid var(--color-border)`

**Shadow Styles (Retro/Print-inspired):**
```css
--shadow-retro: 3px 3px 0px var(--color-shadow);
--shadow-retro-lg: 4px 4px 0px var(--color-shadow);
--shadow-retro-xl: 6px 6px 0px var(--color-shadow);
```

## Component Guidelines

### 1. Buttons

**Classes:**
- Base: `.btn`
- Variants: `.btn-primary`, `.btn-secondary`, `.btn-success`, `.btn-error`, `.btn-warning`
- Sizes: `.btn-xs`, `.btn-sm`, `.btn-lg`
- States: `.btn-disabled`, `.btn-loading`

**Example:**
```rust
button {
    class: "btn btn-primary",
    onclick: move |_| handle_click(),
    "Save Changes"
}
```

### 2. Forms

**Structure:**
```rust
div {
    class: "form-group",
    
    label {
        class: "form-label",
        "Field Label"
    }
    
    input {
        class: "form-input",
        r#type: "text",
        placeholder: "Enter value..."
    }
}
```

**Input Types:**
- `.form-input` - Text inputs
- `.form-select` - Dropdowns
- `.form-textarea` - Multi-line text
- `.form-checkbox` - Checkboxes
- `.form-radio` - Radio buttons

### 3. Cards & Panels

**Card Pattern:**
```rust
div {
    class: "card",
    
    div { class: "card-header", "Title" }
    div { class: "card-body", "Content" }
    div { class: "card-footer", "Actions" }
}
```

**Panel Pattern:**
```rust
div {
    class: "panel",
    "Panel content with more padding"
}
```

### 4. Status Indicators

**Classes:**
- `.status-success`
- `.status-error`
- `.status-warning`
- `.status-info`

**Example:**
```rust
div {
    class: "status-indicator status-success",
    "✓ Operation completed"
}
```

### 5. Layout Utilities

**Flexbox:**
- `.flex` - Display flex
- `.flex-col` - Flex column
- `.items-center` - Align items center
- `.justify-between` - Space between
- `.gap-sm`, `.gap-md`, `.gap-lg` - Gap utilities

**Grid:**
- `.grid` - Display grid
- `.grid-cols-2`, `.grid-cols-3`, `.grid-cols-4` - Column counts
- `.gap-sm`, `.gap-md`, `.gap-lg` - Gap utilities

## Best Practices

### 1. CSS Class Usage

**DO:**
- Use semantic class names from the design system
- Combine utility classes for common patterns
- Create new component classes for repeated patterns

**DON'T:**
- Use inline styles (except for truly dynamic values)
- Create one-off classes for single uses
- Override CSS variables locally

### 2. Component Structure

**Preferred Pattern:**
```rust
#[component]
pub fn MyComponent(props: MyComponentProps) -> Element {
    // State and hooks at the top
    let mut state = use_signal(|| false);
    
    // Event handlers as closures
    let handle_click = move |_| {
        state.set(!state());
    };
    
    // Clean RSX with CSS classes
    rsx! {
        div {
            class: "my-component card",
            
            button {
                class: "btn btn-primary",
                onclick: handle_click,
                "Toggle"
            }
        }
    }
}
```

### 3. Responsive Design

**Breakpoints:**
- Mobile: < 640px
- Tablet: 640px - 1024px
- Desktop: > 1024px

**Responsive Classes:**
- `.hidden-mobile` - Hide on mobile
- `.hidden-desktop` - Hide on desktop
- `.grid-responsive` - Responsive grid

### 4. Accessibility

**Requirements:**
- All interactive elements must have focus styles
- Use semantic HTML elements
- Include ARIA labels where needed
- Ensure sufficient color contrast

### 5. Performance

**Guidelines:**
- Minimize component re-renders
- Use CSS classes instead of inline styles
- Avoid deep CSS selector nesting
- Lazy load heavy components

## Migration Guide

### Converting Inline Styles to Classes

**Before:**
```rust
div {
    style: "padding: 8px 12px; margin: 4px 0; border-radius: 4px;",
    "Content"
}
```

**After:**
```rust
div {
    class: "p-sm my-xs rounded-sm",
    "Content"
}
```

### Creating New Components

1. Check if existing components can be reused
2. Follow the component structure pattern
3. Use design system tokens (colors, spacing, etc.)
4. Create component-specific CSS only when needed
5. Document any new patterns

## CSS Architecture

### File Organization

```
/public/
├── main.css           # Main entry point
├── styles.css         # CSS variables & base styles
├── utilities.css      # Utility classes
├── components.css     # Reusable component styles
└── [feature].css      # Feature-specific styles
```

### Import Order

1. Base styles & variables
2. Utility classes
3. Component styles
4. Feature-specific styles
5. Overrides (if needed)

## Maintenance

### Adding New Styles

1. Check if existing utilities cover the need
2. If not, determine if it's a utility or component pattern
3. Add to appropriate CSS file
4. Update this documentation
5. Consider creating a reusable component

### Deprecating Styles

1. Mark as deprecated in comments
2. Update all usages to new patterns
3. Remove after one release cycle
4. Update documentation

## Tools & Resources

- **CSS Variables Inspector**: Browser DevTools
- **Component Gallery**: `/docs/components` (future)
- **Design Tokens**: See `styles.css`
- **Icons**: Use emoji or icon fonts consistently

## Version History

- **v1.0** (January 2025): Initial standards document
- Consolidated CSS architecture
- Removed inline styles from validation components
- Created reusable patterns