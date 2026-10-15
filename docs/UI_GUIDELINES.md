# Seaglass UI Guidelines

This document outlines the UI patterns, components, and best practices for the Seaglass application.

## Table of Contents

1. [Design System Overview](#design-system-overview)
2. [CSS Architecture](#css-architecture)
3. [Component Library](#component-library)
4. [Styling Best Practices](#styling-best-practices)
5. [Accessibility Guidelines](#accessibility-guidelines)

## Design System Overview

Seaglass uses a retro-brutalist design aesthetic with:
- **Monospace typography** (JetBrains Mono, Space Mono)
- **Sharp borders** with minimal radius
- **Print-style shadows** (solid offsets, no blur)
- **Limited color palette** with semantic meaning
- **Grid-based layouts** inspired by terminal interfaces

### Design Principles

1. **Clarity over Beauty**: Function comes first, aesthetics support usability
2. **Consistency**: Same patterns used throughout the application
3. **Performance**: Minimal CSS, no unnecessary animations
4. **Accessibility**: High contrast, clear focus states, keyboard navigation

## CSS Architecture

### File Structure

```
public/css/
├── main.css              # Entry point, imports all other files
├── variables.css         # CSS custom properties
├── themes.css           # Theme definitions (light, dark, high-contrast)
├── reset.css            # Browser reset and normalization
├── layout.css           # Layout utilities and structure
├── utilities.css        # Atomic utility classes
├── forms.css            # Form element styles
├── tables.css           # Table and data grid styles
├── messages.css         # Alerts, toasts, and notifications
└── components/          # Component-specific styles
    ├── modal.css
    ├── tabs.css
    ├── validation.css
    ├── card.css
    ├── panel.css
    └── icon.css
```

### CSS Variables

All design tokens are defined as CSS custom properties in `variables.css`:

```css
/* Typography */
--font-size-xs: 0.75rem;   /* 12px */
--font-size-sm: 0.875rem;  /* 14px */
--font-size-base: 1rem;    /* 16px */
--font-size-lg: 1.125rem;  /* 18px */
--font-size-xl: 1.25rem;   /* 20px */
--font-size-2xl: 1.5rem;   /* 24px */
--font-size-3xl: 2rem;     /* 32px */

/* Spacing */
--spacing-xs: 0.25rem;   /* 4px */
--spacing-sm: 0.5rem;    /* 8px */
--spacing-md: 1rem;      /* 16px */
--spacing-lg: 1.5rem;    /* 24px */
--spacing-xl: 2rem;      /* 32px */
--spacing-2xl: 3rem;     /* 48px */

/* Colors */
--color-primary: #FF6B6B;
--color-secondary: #E0E0D8;
--color-success: #4CAF50;
--color-error: #F44336;
--color-warning: #FFC107;
--color-info: #2196F3;
```

### Utility Classes

We use atomic utility classes for common patterns:

#### Display
- `d-none`, `d-block`, `d-inline`, `d-flex`, `d-grid`

#### Flexbox
- `flex-row`, `flex-column`
- `justify-start`, `justify-center`, `justify-between`
- `align-start`, `align-center`, `align-end`
- `gap-xs`, `gap-sm`, `gap-md`, `gap-lg`

#### Spacing
- Margin: `m-0`, `m-sm`, `m-md`, `m-lg` (also directional: `mt-`, `mr-`, `mb-`, `ml-`)
- Padding: `p-0`, `p-sm`, `p-md`, `p-lg` (also directional: `pt-`, `pr-`, `pb-`, `pl-`)

#### Typography
- Size: `text-xs`, `text-sm`, `text-base`, `text-lg`, `text-xl`, `text-2xl`
- Weight: `font-normal`, `font-medium`, `font-bold`
- Alignment: `text-left`, `text-center`, `text-right`
- Transform: `text-uppercase`, `text-lowercase`, `text-capitalize`

#### Colors
- Text: `text-primary`, `text-secondary`, `text-success`, `text-error`, `text-warning`
- Background: `bg-primary`, `bg-secondary`, `bg-surface`, `bg-elevated`

## Component Library

### Buttons

```rust
use components::ui::{Button, ButtonVariant, ButtonSize};

Button {
    variant: ButtonVariant::Primary,
    size: ButtonSize::Medium,
    onclick: move |_| { /* handler */ },
    "Click me"
}
```

Variants: `Primary`, `Secondary`, `Success`, `Error`, `Warning`
Sizes: `Small`, `Medium`, `Large`

### Forms

```rust
use components::ui::{FormGroup, FormLabel, FormInput};

FormGroup {
    FormLabel { text: "Username", required: true }
    FormInput {
        value: username(),
        onchange: move |val| username.set(val),
        placeholder: "Enter username",
    }
}
```

Form components:
- `FormGroup`: Container for form fields
- `FormLabel`: Label with optional required indicator
- `FormInput`: Text input with validation states
- `FormSelect`: Dropdown select
- `FormTextarea`: Multi-line text input
- `FormCheckbox`: Checkbox with label
- `FormError`: Error message display

### Layout Components

#### Stack
Linear layout with consistent spacing:
```rust
Stack {
    direction: StackDirection::Vertical,
    spacing: StackSpacing::Medium,
    // children
}
```

#### Grid
Responsive grid layout:
```rust
Grid {
    columns: GridColumns::Three,
    spacing: GridSpacing::Medium,
    // children
}
```

#### Card
Content container with optional shadow:
```rust
Card {
    shadow: true,
    CardHeader { "Title" }
    CardBody { /* content */ }
    CardFooter { /* actions */ }
}
```

#### Panel
Elevated content section:
```rust
Panel {
    title: Some("Panel Title"),
    shadow: true,
    // content
}
```

### Icons

SVG-based icon system with emoji fallbacks:

```rust
use components::ui::{Icon, IconName, IconSize};

Icon {
    icon: IconName::Save,
    size: IconSize::Medium,
    color: "var(--color-primary)",
}
```

Available icons include:
- File operations: `File`, `FileAdd`, `FileExport`, `FileImport`
- Actions: `Add`, `Remove`, `Edit`, `Delete`, `Save`, `Check`
- Navigation: `ArrowUp`, `ArrowDown`, `Menu`, `Home`
- Status: `Info`, `Warning`, `Error`, `Success`
- Data: `Database`, `Table`, `Column`, `Transform`

### Modals

Use `TerminalDialog` from `seaglass_ui::primitives`; the older modal compatibility shim is retired.

```rust
TerminalDialog {
    is_open: show_modal,
    title: "Confirm Action".to_string(),
    scale: DialogSize::Medium,
    on_close: move |_| show_modal.set(false),
    footer: rsx! {
        Button { variant: ButtonVariant::Secondary, "Cancel" }
        Button { variant: ButtonVariant::Primary, "Confirm" }
    },

    // content
}
```

### Tabs

Use `TerminalTabs` and primitive `TabItem`; the older tabs compatibility shim is retired.

```rust
TerminalTabs {
    tabs: vec![
        TabItem {
            id: "tab1".to_string(),
            label: "First Tab".to_string(),
            icon: Some("📊".to_string()),
            content: rsx! { /* tab content */ },
            is_disabled: None,
        },
        // more tabs
    ],
    active_tab,
    on_tab_change: move |id| active_tab.set(id),
}
```

## Styling Best Practices

### 1. Never Use Inline Styles

❌ **Don't:**
```rust
div {
    style: "display: flex; gap: 16px; padding: 20px;",
}
```

✅ **Do:**
```rust
div {
    class: "d-flex gap-md p-lg",
}
```

### 2. Use Semantic Classes

Prefer component-specific classes over generic utilities for complex patterns:

```rust
// For a validation form
div {
    class: "validation-form", // not "d-flex flex-column gap-md p-lg"
}
```

### 3. Combine Classes Properly

When combining multiple classes:
```rust
div {
    class: "card shadow p-lg text-center",
}
```

### 4. Theme-Aware Styling

Always use CSS variables for colors:
```rust
// This automatically adapts to theme changes
Icon {
    color: "var(--color-primary)",
}
```

### 5. Responsive Design

Use responsive utility classes:
```rust
div {
    class: "d-none md:d-block", // Hidden on mobile, visible on tablet+
}
```

## Accessibility Guidelines

### 1. Focus States

All interactive elements must have visible focus indicators:
```css
.btn:focus {
    outline: 2px solid var(--color-primary);
    outline-offset: 2px;
}
```

### 2. Color Contrast

- Text on background: minimum 4.5:1 ratio
- Large text: minimum 3:1 ratio
- Use high-contrast theme for better accessibility

### 3. Keyboard Navigation

- All interactive elements accessible via Tab
- Modal dialogs trap focus
- Escape key closes modals/dropdowns

### 4. ARIA Labels

Use semantic HTML and ARIA labels where needed:
```rust
button {
    "aria-label": "Delete item",
    Icon { icon: IconName::Delete }
}
```

### 5. Screen Reader Support

- Use semantic HTML elements
- Provide alternative text for icons
- Announce dynamic content changes

## Migration Guide

When updating existing components:

1. **Remove all inline styles**
   - Search for `style:` attributes
   - Replace with appropriate utility classes

2. **Update color values**
   - Replace hardcoded colors with CSS variables
   - Use semantic color names (primary, success, error)

3. **Use new components**
   - Replace custom buttons with `Button` component
   - Use `FormGroup` for form layouts
   - Implement `Icon` component instead of emojis

4. **Test theme switching**
   - Verify components work in light/dark themes
   - Check high-contrast mode compatibility

## Examples

### Complete Form Example

```rust
Card {
    CardHeader {
        h2 { "User Settings" }
    }
    CardBody {
        Stack {
            spacing: StackSpacing::Medium,
            
            FormGroup {
                FormLabel { text: "Display Name", required: true }
                FormInput {
                    value: name(),
                    onchange: move |val| name.set(val),
                    error: name_error(),
                }
                if name_error() {
                    FormError { message: "Name is required" }
                }
            }
            
            FormGroup {
                FormLabel { text: "Theme" }
                FormSelect {
                    value: theme(),
                    onchange: move |val| theme.set(val),
                    option { value: "light", "Light" }
                    option { value: "dark", "Dark" }
                    option { value: "high-contrast", "High Contrast" }
                }
            }
            
            FormGroup {
                FormCheckbox {
                    checked: notifications(),
                    onchange: move |val| notifications.set(val),
                    label: "Enable notifications",
                }
            }
        }
    }
    CardFooter {
        Button {
            variant: ButtonVariant::Secondary,
            "Cancel"
        }
        Button {
            variant: ButtonVariant::Primary,
            Icon { icon: IconName::Save }
            "Save Changes"
        }
    }
}
```

### Data Table with Actions

```rust
div {
    class: "table-container",
    
    table {
        class: "data-table",
        
        thead {
            tr {
                th { "ID" }
                th { "Name" }
                th { "Status" }
                th { "Actions" }
            }
        }
        
        tbody {
            for item in items {
                tr {
                    key: "{item.id}",
                    td { "{item.id}" }
                    td { "{item.name}" }
                    td {
                        Badge {
                            variant: if item.active { 
                                BadgeVariant::Success 
                            } else { 
                                BadgeVariant::Error 
                            },
                            text: if item.active { "Active" } else { "Inactive" }
                        }
                    }
                    td {
                        class: "d-flex gap-sm",
                        IconButton {
                            icon: IconName::Edit,
                            tooltip: Some("Edit item"),
                            onclick: move |_| edit_item(item.id),
                        }
                        IconButton {
                            icon: IconName::Delete,
                            variant: ButtonVariant::Error,
                            tooltip: Some("Delete item"),
                            onclick: move |_| delete_item(item.id),
                        }
                    }
                }
            }
        }
    }
}
```