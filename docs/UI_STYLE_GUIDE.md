# Seaglass UI Style Guide

This document outlines the standardized UI components and styling patterns used throughout the Seaglass application.

## Overview

Seaglass uses a consistent design system based on:
- Semantic component classes (e.g., `btn`, `form-input`, `card`)
- Utility classes for spacing, layout, and typography
- CSS variables for theming
- Minimal inline styles

## Component Classes

### Buttons

All buttons must use the `btn` base class plus a variant modifier:

```html
<!-- Primary button -->
<button class="btn btn-primary">Save</button>

<!-- Secondary button -->
<button class="btn btn-secondary">Cancel</button>

<!-- Icon-only button -->
<button class="btn btn-icon">×</button>

<!-- Destructive button -->
<button class="btn btn-error">Delete</button>

<!-- Warning button -->
<button class="btn btn-warning">Proceed with Caution</button>

<!-- Success button -->
<button class="btn btn-success">Confirm</button>
```

**Size Modifiers:**
- `btn-sm` - Small button
- `btn-lg` - Large button

**Additional Classes:**
- Can be combined with utility classes: `btn btn-primary flex items-center gap-xs`

### Form Elements

#### Text Inputs
```html
<!-- Standard input -->
<input class="form-input" type="text" />

<!-- Small input -->
<input class="form-input form-input-sm" type="text" />

<!-- Column-specific input -->
<input class="form-input form-input-column" type="text" />

<!-- Borderless input (for inline editing) -->
<input class="form-input-borderless" type="text" />
```

#### Select Elements
```html
<!-- Standard select -->
<select class="form-select">
  <option>Option 1</option>
</select>

<!-- Small select -->
<select class="form-select form-select-sm">
  <option>Option 1</option>
</select>
```

#### Textareas
```html
<!-- Standard textarea -->
<textarea class="form-textarea"></textarea>

<!-- Small textarea -->
<textarea class="form-textarea form-textarea-small"></textarea>

<!-- Large textarea -->
<textarea class="form-textarea form-textarea-large"></textarea>

<!-- Extra large textarea (for code) -->
<textarea class="form-textarea form-textarea-xlarge"></textarea>
```

#### Form Groups
```html
<div class="form-group">
  <label class="form-label">Field Label</label>
  <input class="form-input" type="text" />
</div>
```

### Cards and Panels

#### Cards
```html
<!-- Basic card -->
<div class="card">
  <div class="card-header">Title</div>
  <div class="card-body">Content</div>
  <div class="card-actions">Actions</div>
</div>

<!-- Hoverable card -->
<div class="card card-hover">Content</div>

<!-- Compact card -->
<div class="card card-compact">Content</div>
```

#### Panels
```html
<!-- Basic panel -->
<div class="panel">
  <div class="panel-header">
    <h2>Panel Title</h2>
    <div class="panel-header-controls">
      <button class="btn btn-secondary btn-sm">Action</button>
    </div>
  </div>
  <div class="panel-body">Content</div>
</div>

<!-- Panel variants -->
<div class="panel panel-timeline">Timeline content</div>
<div class="panel panel-column-management">Column management</div>
```

### Modals

```html
<!-- Modal overlay -->
<div class="modal-overlay">
  <!-- Modal dialog -->
  <div class="modal-dialog">
    <div class="modal-header">
      <h3>Modal Title</h3>
      <button class="btn btn-icon">×</button>
    </div>
    <div class="modal-body">
      Modal content
    </div>
    <div class="modal-footer">
      <button class="btn btn-secondary">Cancel</button>
      <button class="btn btn-primary">Save</button>
    </div>
  </div>
</div>

<!-- Alternative modal structure -->
<div class="modal flex items-center justify-center">
  <div class="modal-content">
    <!-- Content -->
  </div>
</div>
```

### Tables

```html
<div class="table-container">
  <table class="data-table">
    <thead>
      <tr>
        <th>Column 1</th>
        <th>Column 2</th>
      </tr>
    </thead>
    <tbody>
      <tr>
        <td>Data 1</td>
        <td>Data 2</td>
      </tr>
    </tbody>
  </table>
</div>

<!-- Column hoverable table -->
<table class="data-table column-hoverable">
  <!-- Table content -->
</table>
```

### Navigation

#### Tabs
```html
<div class="tabs tabs-navigation bg-secondary border-b">
  <button class="tab">Tab 1</button>
  <button class="tab active">Tab 2</button>
  <button class="tab">Tab 3</button>
</div>
<div class="tab-content">
  <!-- Tab panel content -->
</div>
```

#### Menus
```html
<div class="menu-bar">
  <div class="menu-dropdown">
    <button class="btn btn-secondary">File</button>
    <div class="menu-dropdown-content">
      <div class="menu-item">New</div>
      <div class="menu-separator"></div>
      <div class="menu-item">Open</div>
    </div>
  </div>
</div>
```

#### Context Menus
```html
<div class="context-menu-backdrop">
  <div class="context-menu">
    <div class="context-menu-header">Actions</div>
    <div class="context-menu-item">
      <span class="menu-label">Copy</span>
      <span class="menu-shortcut">Ctrl+C</span>
    </div>
    <div class="context-menu-separator"></div>
    <div class="context-menu-item">
      <span class="menu-label">Paste</span>
    </div>
  </div>
</div>
```

### Badges and Tags

```html
<!-- Basic badge -->
<span class="badge">Default</span>

<!-- Badge variants -->
<span class="badge badge-primary">Primary</span>
<span class="badge badge-secondary">Secondary</span>
<span class="badge badge-success">Success</span>
<span class="badge badge-warning">Warning</span>
<span class="badge badge-error">Error</span>

<!-- Badge with remove button -->
<span class="badge badge-primary inline-flex items-center gap-xs">
  Tag Name
  <button class="badge-remove-btn">×</button>
</span>

<!-- Type badge (for column types) -->
<span class="type-badge type-string">String</span>
<span class="type-badge type-int">Int</span>
<span class="type-badge type-float">Float</span>
```

### Alerts and Messages

```html
<!-- Alert variants -->
<div class="alert alert-info">Information message</div>
<div class="alert alert-success">Success message</div>
<div class="alert alert-warning">Warning message</div>
<div class="alert alert-error">Error message</div>

<!-- Inline text messages -->
<span class="text-error">Error text</span>
<span class="text-warning">Warning text</span>
<span class="text-success">Success text</span>
<span class="text-info">Info text</span>
```

### Empty States

```html
<div class="empty-state">
  <div class="empty-state-content empty-state-info">
    <h3>No Data Available</h3>
    <p>Upload a file to get started</p>
  </div>
</div>
```

## Utility Classes

### Spacing
- Padding: `p-xs`, `p-sm`, `p-md`, `p-lg`, `p-xl`
- Margin: `m-xs`, `m-sm`, `m-md`, `m-lg`, `m-xl`
- Specific sides: `pt-sm`, `pb-md`, `ml-lg`, `mr-xs`

### Layout
- Flexbox: `flex`, `inline-flex`, `flex-col`, `flex-row`
- Alignment: `items-center`, `items-start`, `items-end`
- Justification: `justify-center`, `justify-between`, `justify-end`
- Gap: `gap-xs`, `gap-sm`, `gap-md`, `gap-lg`

### Typography
- Size: `text-xs`, `text-sm`, `text-base`, `text-lg`, `text-xl`
- Weight: `font-light`, `font-normal`, `font-medium`, `font-semibold`, `font-bold`
- Color: `text-primary`, `text-secondary`, `text-dim`
- Alignment: `text-left`, `text-center`, `text-right`

### Display
- `hidden`, `block`, `inline`, `inline-block`
- `w-full`, `h-full`
- `overflow-hidden`, `overflow-auto`, `overflow-y-auto`

### Borders and Radius
- Border: `border`, `border-t`, `border-b`, `border-l`, `border-r`
- Radius: `rounded`, `rounded-sm`, `rounded-md`, `rounded-lg`

### Background
- `bg-primary`, `bg-secondary`, `bg-panel`, `bg-input`
- `bg-error`, `bg-warning`, `bg-success`, `bg-info`

### Other
- `cursor-pointer`, `select-none`
- `shadow-sm`, `shadow-md`, `shadow-lg`
- `z-10`, `z-50`, `z-100`

## Best Practices

1. **Always use semantic component classes** - Start with the appropriate component class (e.g., `btn`, `form-input`)
2. **Add variant modifiers** - Use modifiers for different states/types (e.g., `btn-primary`, `btn-error`)
3. **Apply utility classes last** - Add utilities for spacing, layout, etc. after component classes
4. **Avoid inline styles** - Extract common patterns to utility classes
5. **Use CSS variables** - Reference theme variables for colors, spacing, etc.
6. **Keep class lists organized** - Order: component → variant → size → utilities

## Examples

### Complete Form
```html
<div class="card">
  <div class="card-header">
    <h3 class="text-lg font-semibold">User Settings</h3>
  </div>
  <div class="card-body p-lg">
    <div class="form-group mb-md">
      <label class="form-label">Name</label>
      <input class="form-input" type="text" placeholder="Enter name" />
    </div>
    <div class="form-group mb-md">
      <label class="form-label">Role</label>
      <select class="form-select">
        <option>Admin</option>
        <option>User</option>
      </select>
    </div>
    <div class="form-group">
      <label class="form-label">Bio</label>
      <textarea class="form-textarea" rows="3"></textarea>
    </div>
  </div>
  <div class="card-actions flex justify-end gap-sm">
    <button class="btn btn-secondary">Cancel</button>
    <button class="btn btn-primary">Save Changes</button>
  </div>
</div>
```

### Modal Dialog
```html
<div class="modal-overlay">
  <div class="modal-dialog">
    <div class="modal-header flex justify-between items-center">
      <h3 class="text-lg font-semibold">Confirm Delete</h3>
      <button class="btn btn-icon">×</button>
    </div>
    <div class="modal-body">
      <p class="text-warning mb-md">
        This action cannot be undone. Are you sure?
      </p>
      <div class="alert alert-warning">
        All associated data will be permanently deleted.
      </div>
    </div>
    <div class="modal-footer flex justify-end gap-md">
      <button class="btn btn-secondary">Cancel</button>
      <button class="btn btn-error">Delete</button>
    </div>
  </div>
</div>
```

## Migration Guide

When updating existing code:

1. Replace custom button classes:
   - `btn-apply` → `btn btn-primary`
   - `rule-delete-btn` → `btn btn-error btn-sm`
   - Custom dropdown buttons → `btn btn-secondary`

2. Replace custom input classes:
   - `input-params` → `form-input`
   - `node-name-input` → `form-input form-input-sm`
   - `search-input` → `form-input`

3. Replace custom card/panel classes:
   - `collection-card` → `card`
   - `template-card` → `card card-hover`
   - `transformation-card` → `card`

4. Replace custom dialog classes:
   - `validation-dialog-overlay` → `modal-overlay`
   - `validation-dialog` → `modal-dialog`
   - `dialog-actions` → `modal-footer`

5. Replace error/status classes:
   - `file-status error` → `text-error`
   - `file-status success` → `text-success`
   - `validation-error inline` → `text-error text-xs`