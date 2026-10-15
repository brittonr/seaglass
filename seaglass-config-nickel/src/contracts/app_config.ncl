# Contract for AppConfig — user-overridable application settings.

{
  ThemeConfig = {
    name | String | optional,
  },

  KeybindingsConfig = {
    save | String | optional,
    undo | String | optional,
    redo | String | optional,
    copy | String | optional,
    paste | String | optional,
    find | String | optional,
  },

  AppConfig = {
    theme | ThemeConfig | optional,
    keybindings | KeybindingsConfig | optional,
  },
}
