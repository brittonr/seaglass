# CSS Conventions and Migration Guide

## CSS Migration Audit Results

### Current State Overview

1. **Total inline styles**: 830+ instances across the codebase
2. **Files with most inline styles**:
   - `src/components/validation_import_export_panel.rs`: 119 instances
   - `src/utils/ui_helpers.rs`: 94 instances
   - `src/components/validation_display.rs`: 24 instances
   - `src/components/validation_status.rs`: 23 instances

3. **CSS Files Structure**:
   - `public/styles.css`: Main design system with CSS variables
   - `public/utilities.css`: Utility classes following design system
   - `public/components.css`: Reusable component classes
   - `public/tailwind.css`: Tailwind CSS (if used)
   - Specialized files: `panel-styles.css`, `table-styles-improved.css`, etc.

### Key Findings

#### 1. **Common Inline Style Patterns**
Most frequent inline styles that should be converted to utility classes:

```rust
// Layout patterns (31 occurrences)
style: "min-width: 100px; font-size: 13px;"
style: "flex-grow: 1;"
style: "display: flex; gap: 8px; align-items: center; margin-bottom: 8px;"
style: "display: flex; gap: 8px; align-items: center;"

// Form patterns
style: "width: 100%; padding: 12px; border: 1px solid var(--color-border); border-radius: 4px; background: var(--color-background);"

// Text patterns
style: "font-size: 0.8em; color: var(--color-text-secondary);"
style: "display: block; margin-bottom: 8px; font-weight: 500; color: var(--color-text);"
```

#### 2. **Missing CSS Variables**
Variables used in Rust code but not defined in styles.css:
- `--color-apply-button`
- `--color-apply-button-text`
- `--color-background-elevated`
- `--color-primary-bg`
- `--color-secondary-bg`
- `--color-input-bg`
- `--color-text`
- `--color-text-secondary`
- `--color-highlight`

#### 3. **Missing Utility Classes**
Common patterns that need utility classes:
- Input row layouts
- Form labels
- Modal sizes
- Gradient backgrounds
- Icon sizes
- Tooltips/popovers positioning

### Recommended Actions

#### 1. **Create Missing Utility Classes**

Add to `utilities.css`:

```css
/* Layout Utilities - Extended */
.min-w-100 { min-width: 100px; }
.flex-grow { flex-grow: 1; }
.flex-shrink-0 { flex-shrink: 0; }

/* Form Layout Utilities */
.input-row {
    display: flex;
    gap: var(--spacing-sm);
    align-items: center;
    margin-bottom: var(--spacing-sm);
}

.form-label-inline {
    min-width: 100px;
    font-size: var(--font-size-xs);
    font-weight: 500;
}

/* Modal Utilities */
.modal-large {
    width: 90vw;
    height: 85vh;
    max-width: 1000px;
}

.modal-xlarge {
    width: 90vw;
    height: 85vh;
    max-width: 1200px;
}

/* Background Utilities */
.bg-gradient-primary {
    background: linear-gradient(135deg, var(--color-primary-bg) 0%, var(--color-secondary-bg) 100%);
}

/* Position Utilities */
.tooltip-above {
    position: absolute;
    bottom: 100%;
    left: 50%;
    transform: translateX(-50%);
}
```

#### 2. **Add Missing Component Classes**

Add to `components.css`:

```css
/* Form Components - Extended */
.form-input-full {
    width: 100%;
    padding: var(--spacing-md);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-sm);
    background: var(--color-background);
}

.form-textarea-medium {
    width: 100%;
    padding: var(--spacing-sm) var(--spacing-md);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-sm);
    background: var(--color-background);
    min-height: 60px;
}

.form-textarea-large {
    width: 100%;
    padding: var(--spacing-md);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-sm);
    background: var(--color-background);
    min-height: 200px;
    font-family: monospace;
}

/* Button Components - Extended */
.btn-apply {
    padding: var(--spacing-sm) var(--spacing-md);
    border: none;
    background: var(--color-primary);
    color: white;
    border-radius: var(--radius-md);
    cursor: pointer;
    font-weight: 500;
}

.btn-cancel {
    padding: var(--spacing-sm) var(--spacing-md);
    border: 1px solid var(--color-border);
    background: var(--color-background);
    color: var(--color-text);
    border-radius: var(--radius-md);
    cursor: pointer;
}

/* Icon Components */
.icon-large {
    font-size: 4em;
}

.icon-xlarge {
    font-size: 6em;
}

/* Status Components */
.status-label {
    font-size: var(--font-size-xs);
    font-weight: bold;
    margin: 0 0 var(--spacing-xs) 0;
}

.help-text {
    font-size: var(--font-size-xs);
    color: var(--color-text-secondary);
}
```

#### 3. **Define Missing CSS Variables**

Add to the `:root` section in `styles.css`:

```css
/* Additional color variables */
--color-text: #1a1a1a;
--color-text-secondary: #666666;
--color-text-dim: #999999;

--color-primary: #4682b4;
--color-primary-hover: #5692c4;
--color-primary-bg: rgba(70, 130, 180, 0.1);
--color-primary-alpha: rgba(70, 130, 180, 0.2);

--color-secondary: #6c757d;
--color-secondary-bg: rgba(108, 117, 125, 0.1);

--color-background-elevated: #fafafa;
--color-input-bg: #ffffff;

--color-apply-button: #4682b4;
--color-apply-button-text: #ffffff;

--color-border-hover: #333333;
--color-highlight: #fffacd;
```

### Migration Strategy

#### Phase 1: High-Impact Files (Week 1)
1. `ui_helpers.rs` - Convert all input row patterns
2. `validation_import_export_panel.rs` - Use modal and form utilities
3. `validation_display.rs` - Convert dropdown positioning

#### Phase 2: Form Components (Week 2)
1. Convert all form-related inline styles
2. Standardize input/textarea/select styling
3. Create consistent button variants

#### Phase 3: Layout Components (Week 3)
1. Replace flex layout inline styles
2. Standardize spacing and gaps
3. Convert modal and panel sizing

#### Phase 4: Cleanup (Week 4)
1. Remove redundant CSS files
2. Document remaining inline styles (if justified)
3. Create component style guide

### Style Priority Order

When multiple approaches are available:
1. **Utility classes** for single properties (`.mb-md`, `.text-sm`)
2. **Component classes** for complex patterns (`.btn`, `.card`)
3. **Inline styles** only for dynamic values (calculated positions)

### Component Patterns to Extract

1. **Input Row Pattern**
   ```rust
   // Instead of:
   style: "display: flex; gap: 8px; align-items: center; margin-bottom: 8px;"
   // Use:
   class: "input-row"
   ```

2. **Form Label Pattern**
   ```rust
   // Instead of:
   style: "min-width: 100px; font-size: 13px;"
   // Use:
   class: "form-label-inline"
   ```

3. **Modal Sizing Pattern**
   ```rust
   // Instead of:
   style: "width: 90vw; height: 85vh; max-width: 1000px;"
   // Use:
   class: "modal-large"
   ```

### Validation Considerations

- Ensure all color variables are defined before use
- Test theme switching if implemented
- Verify responsive behavior isn't broken
- Check accessibility (contrast ratios)

### Next Steps

1. **Immediate**: Add missing CSS variables to prevent errors
2. **Short-term**: Create high-frequency utility classes
3. **Medium-term**: Migrate components file by file
4. **Long-term**: Create living style guide documentation