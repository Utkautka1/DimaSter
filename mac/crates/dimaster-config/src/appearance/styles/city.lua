{
  widgets = { statusbar = true, monitor = true, minimap = true, docker = true }, scrollbar = true,
  window = { opacity = 0.96, blur = false }, padding = { x = 26, y = 20 },
  effects = { cursor_animation = true, cursor_trail = false, cursor_blink = false },
  cursor = { shape = "block", radius = 4, opacity = 0.75, pulse = true, pulse_period = 1800, pulse_min = 0.5 },
  ui = { panel = { radius = 10, padding = 10, opacity = 0.92 }, palette = { position = "top" },
    title = { align = "left", padding = 12,
    icons = { line = 2, round = true, backdrop_radius = 5, backdrop_opacity = 0.12 },
    buttons = {
      { action = "minimize", icon = "M6 16H18" },
      { action = "maximize", icon = "M6 6H11V11H6ZM13 6H18V11H13ZM6 13H11V18H6ZM13 13H18V18H13Z" },
      { action = "close", icon = "M7 7L17 17M17 7L7 17" } } } },
}
