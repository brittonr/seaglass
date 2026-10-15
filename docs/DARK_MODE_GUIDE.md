# Dark Mode Guide

Seaglass provides a built-in dark mode theme for comfortable viewing in low-light environments.

## Overview

The application includes two pre-configured themes:
- **Light Theme** - Default bright theme with white background
- **Dark Theme** - Dark theme with reduced eye strain for night work

Themes are automatically persisted to browser storage and restored on application reload.

## How to Switch Themes

### Method 1: Theme Menu
1. Click the **Theme** menu in the menu bar
2. Select your preferred theme from the dropdown
3. The current theme is marked with a ✓ checkmark

### Method 2: Keyboard Shortcut
Press `Ctrl+Shift+D` to quickly toggle between Light and Dark themes.

## Theme Features

### Light Theme
- White background (#FFFFFF)
- Black text (#000000)
- Orange primary color (#FF6600)
- High contrast borders
- Optimized for bright environments

### Dark Theme
- Dark background (#1A1A1A)
- White text (#FFFFFF)
- Orange primary color (#FF6600)
- Softer borders for reduced eye strain
- Optimized for low-light environments

## Technical Details

### Theme System Architecture
- Themes defined in `src/theme.ncl`
- CSS variables for dynamic theming
- React-style theme provider component
- Automatic persistence to LocalStorage

### CSS Variables
The theme system uses CSS custom properties (variables) for all colors:
```css
--color-primary: #FF6600;
--color-background: #FFFFFF;
--color-text: #000000;
--color-border: #000000;
/* ... and many more */
```

### Adding Custom Themes
To add a new theme, edit `src/theme.ncl`:
```json
{
  "name": "Custom",
  "colors": {
    "primary": "#your-color",
    "background": "#your-background",
    "text": "#your-text-color",
    // ... other colors
  }
}
```

## Accessibility Considerations

Both themes are designed with accessibility in mind:
- Sufficient color contrast ratios (WCAG AA compliant)
- Clear visual hierarchy
- Consistent interactive element styling
- No color-only information conveyance

## Future Enhancements

- Auto-switch based on system preference
- Custom theme creator UI
- Per-component theme overrides
- High contrast theme option
- Theme transition animations