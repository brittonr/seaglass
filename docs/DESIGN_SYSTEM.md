# Seaglass Design System

## Overview

The Seaglass design system provides a consistent, maintainable, and scalable approach to building user interfaces. It follows a component-based architecture with standardized styling patterns.

## Architecture

### CSS Structure

```
/public/css/
├── main.css              # Entry point - imports all other CSS files
├── variables.css         # Design tokens (colors, spacing, typography)
├── themes.css           # Theme definitions
├── reset.css            # CSS reset/normalize
├── layout.css           # Layout utilities and grid system
├── utilities.css        # Atomic utility classes
├── forms.css            # Form element styles
├── tables.css           # Table styles
├── messages.css         # Alert and message styles
└── components/          # Component-specific styles
    ├── button.css
    ├── card.css
    ├── modal.css
    ├── tooltips.css
    ├── dropdowns.css
    └── ...
```

### Component Library

All UI components are located in `src/components/ui/` and follow a consistent pattern:

- **Props-based API** with sensible defaults
- **Variant system** for different visual styles
- **Size options** where applicable
- **Composition support** for complex components

## Design Tokens

### Colors

Colors are defined as CSS variables in `variables.css`:

```css
--color-primary: #ff6600;      /* Orange - Primary actions */
--color-secondary: #f5f5dc;    /* Beige - Secondary elements */
--color-success: #4caf50;      /* Green - Success states */
--color-error: #f44336;        /* Red - Error states */
--color-warning: #ff9800;      /* Amber - Warning states */
--color-info: #2196f3;         /* Blue - Informational */
```

### Spacing

Consistent spacing scale:

```css
--spacing-xs: 4px;
--spacing-sm: 8px;
--spacing-md: 16px;
--spacing-lg: 24px;
--spacing-xl: 32px;
```

### Typography

```css
--font-family-base: 'Inter', -apple-system, sans-serif;
--font-family-mono: 'JetBrains Mono', monospace;

--font-size-xs: 0.75rem;    /* 12px */
--font-size-sm: 0.875rem;   /* 14px */
--font-size-md: 1rem;       /* 16px */
--font-size-lg: 1.125rem;   /* 18px */
--font-size-xl: 1.25rem;    /* 20px */
```

## Component Guidelines

### Button Component

```rust
use crate::components::ui::button::{Button, ButtonSize, ButtonVariant};

Button {
    variant: ButtonVariant::Primary,
    size: ButtonSize::Medium,
    onclick: Some(move |_| { /* handler */ }),
    "Click me"
}
```

**Variants:**
- `Primary` - Primary actions
- `Secondary` - Secondary actions
- `Success` - Positive actions
- `Error` - Destructive actions
- `Warning` - Actions requiring caution

**Sizes:**
- `Small` - Compact UI elements
- `Medium` - Default size
- `Large` - Prominent actions

### Card Component

```rust
use crate::components::ui::card::{Card, CardHeader, CardBody};

Card {
    shadow: true,
    CardHeader {
        "Card Title"
    }
    CardBody {
        "Card content goes here"
    }
}
```

### Badge Component

```rust
use crate::components::ui::badge::{Badge, BadgeVariant};

Badge {
    variant: BadgeVariant::Success,
    text: "Active",
}
```

### Status Badge Component

```rust
use crate::components::ui::status_badge::{StatusBadge, StatusVariant};

StatusBadge {
    variant: StatusVariant::Processing,
    animated: true,
}
```

### Tooltip Component

```rust
use crate::components::ui::tooltip::{Tooltip, TooltipPosition};

Tooltip {
    tooltip: "Helpful information",
    position: TooltipPosition::Top,
    Button { "Hover me" }
}
```

### Popover Component

```rust
use crate::components::ui::popover::{PopoverTrigger, PopoverPosition};

PopoverTrigger {
    position: PopoverPosition::Bottom,
    content: rsx! {
        div { "Popover content" }
    },
    Button { "Click me" }
}
```

### DataTable Component

```rust
use crate::components::ui::data_table::{DataTable, TableColumn, TableRow};

DataTable {
    columns: vec![
        TableColumn { key: "name", label: "Name", sortable: true, width: None },
        TableColumn { key: "age", label: "Age", sortable: true, width: Some("100px") },
    ],
    rows: table_rows,
    on_sort: Some(move |col| { /* sort handler */ }),
    variant: TableVariant::Striped,
}
```

### Divider Component

```rust
use crate::components::ui::divider::{Divider, DividerOrientation};

Divider {
    orientation: DividerOrientation::Horizontal,
    text: "OR",
}
```

## Utility Classes

### Layout Utilities

```html
<!-- Flexbox -->
<div class="flex items-center justify-between gap-md">

<!-- Grid -->
<div class="grid grid-cols-3 gap-lg">

<!-- Container -->
<div class="container">

<!-- Position -->
<div class="relative">
<div class="absolute top-0 right-0">
```

### Spacing Utilities

```html
<!-- Padding -->
<div class="p-md">      <!-- All sides -->
<div class="px-lg">     <!-- Horizontal -->
<div class="py-sm">     <!-- Vertical -->
<div class="pt-xl">     <!-- Top only -->

<!-- Margin -->
<div class="m-md">      <!-- All sides -->
<div class="mx-auto">   <!-- Horizontal auto -->
<div class="mb-lg">     <!-- Bottom only -->
```

### Typography Utilities

```html
<!-- Font size -->
<p class="text-xs">
<p class="text-sm">
<p class="text-lg">

<!-- Font weight -->
<p class="font-normal">
<p class="font-medium">
<p class="font-bold">

<!-- Text alignment -->
<p class="text-left">
<p class="text-center">
<p class="text-right">

<!-- Text color -->
<p class="text-primary">
<p class="text-secondary">
<p class="text-error">
```

### State Utilities

```html
<!-- Visibility -->
<div class="hidden">
<div class="visible">
<div class="invisible">

<!-- Opacity -->
<div class="opacity-50">
<div class="opacity-75">

<!-- Cursor -->
<div class="cursor-pointer">
<div class="cursor-not-allowed">
```

## Best Practices

### 1. Component Usage

- **Always prefer UI components over raw HTML elements**
- Use the appropriate variant for the context
- Provide meaningful aria-labels for accessibility
- Use consistent sizing across related components

### 2. Styling Approach

- **Never use inline styles** - use utility classes or component props
- Create new utility classes for common patterns
- Use CSS variables for all colors and measurements
- Follow the existing naming conventions

### 3. Responsive Design

- Use the responsive grid system for layouts
- Test components at different screen sizes
- Provide mobile-specific variants when needed
- Use relative units (rem, %) over fixed pixels

### 4. Performance

- Minimize CSS bundle size by reusing utilities
- Use CSS variables for dynamic theming
- Avoid deeply nested selectors
- Leverage CSS Grid and Flexbox for layouts

### 5. Accessibility

- Ensure proper contrast ratios (WCAG AA)
- Provide keyboard navigation support
- Include ARIA labels and roles
- Test with screen readers

## Migration Guide

### Converting Inline Styles

```rust
// Before
div {
    style: "display: flex; gap: 8px; align-items: center;",
}

// After
div {
    class: "flex gap-sm items-center",
}
```

### Replacing HTML Elements

```rust
// Before
button {
    class: "btn btn-primary",
    onclick: handler,
    "Click"
}

// After
Button {
    variant: ButtonVariant::Primary,
    onclick: Some(handler),
    "Click"
}
```

### Using Theme Colors

```rust
// Before
style: "color: #ff6600;"

// After
class: "text-primary"
// or
style: "color: var(--color-primary);"
```

## Theme System

The theme system supports multiple color schemes through CSS variables:

### Creating a New Theme

1. Add theme definition to `themes.css`:

```css
[data-theme="dark"] {
    --color-background: #1a1a1a;
    --color-text: #ffffff;
    --color-primary: #ff8533;
    /* ... other variables */
}
```

2. Apply theme in the application:

```rust
document::eval(r#"
    document.documentElement.setAttribute('data-theme', 'dark');
"#);
```

## Component Creation Guide

When creating new components:

1. **Define Props Structure**
```rust
#[derive(Props, Clone, PartialEq)]
pub struct MyComponentProps {
    #[props(default = String::new())]
    pub class: String,
    pub children: Element,
}
```

2. **Implement Component**
```rust
#[component]
pub fn MyComponent(props: MyComponentProps) -> Element {
    rsx! {
        div {
            class: "my-component {props.class}",
            {props.children}
        }
    }
}
```

3. **Add Styles**
Create `/public/css/components/my-component.css`

4. **Export Component**
Add to `/src/components/ui/mod.rs`

5. **Document Usage**
Add examples to this guide

## Troubleshooting

### Common Issues

1. **Styles not applying**
   - Check that CSS file is imported in `main.css`
   - Verify class names match exactly
   - Check for typos in utility classes

2. **Component not found**
   - Ensure component is exported in `mod.rs`
   - Check import path is correct
   - Verify component name matches

3. **Theme not working**
   - Ensure CSS variables are defined
   - Check theme attribute is applied to root
   - Verify variable names match

## Resources

- [Dioxus Documentation](https://dioxuslabs.com/)
- [CSS Variables Guide](https://developer.mozilla.org/en-US/docs/Web/CSS/Using_CSS_custom_properties)
- [Flexbox Guide](https://css-tricks.com/snippets/css/a-guide-to-flexbox/)
- [Grid Guide](https://css-tricks.com/snippets/css/complete-guide-grid/)