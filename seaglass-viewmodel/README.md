# seaglass-viewmodel

Compatibility facade for framework-agnostic frontend logic.

## Direct import paths

Use narrower crates for new frontend code:

- `seaglass_command_model` — command traits, state access, command history, undo/redo metadata, and shortcut resolution.
- `seaglass_display_model` — table, flow, status, style, menu, formatting, input validation, and display-only helpers.
- `seaglass_validation_viewmodel` — validation editor, form, export, result, summary, and service-type viewmodel helpers.
- `seaglass_viewmodel` — legacy facade that keeps existing command/display/validation imports stable while callers migrate.

Keep runtime-backed shell behavior in facade or frontend shells. Import the command/display model crates when TUI, desktop, or tests only need pure frontend state and formatting logic.
