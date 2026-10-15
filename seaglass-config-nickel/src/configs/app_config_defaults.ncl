# Default application configuration.
#
# Users override values in ~/.config/seaglass/config.ncl (native)
# or localStorage key "seaglass-config" (WASM).
# Missing keys inherit from these defaults via Nickel merge.
# All fields use `| default` so user values take precedence.

{
  theme | default = {
    name | default = "Dark",
  },
  keybindings | default = {
    save | default = "Ctrl+s",
    undo | default = "Ctrl+z",
    redo | default = "Ctrl+y",
    copy | default = "Ctrl+c",
    paste | default = "Ctrl+v",
    find | default = "Ctrl+f",
  },
}
