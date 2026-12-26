-- nspanel: дефолтный конфиг.
-- Копируется в ~/.config/nspanel/config.lua при первом запуске.

return {
    panel = {
        height = 32,
        position = "top",       -- "top" | "bottom" | "left" | "right"
        centered = false,
        auto_hide = false,
        show_borders = true,
        panel_locked = true,
        widgets_locked = true,
    },

    theme = {
        bg = 0xFF202020,
        fg = 0xFFFFFFFF,
        font = "/usr/share/fonts/corefonts/verdana.ttf",
        font_size = 14,
    },
}
