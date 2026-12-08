-- Advanced Clock screen
-- Large time display with date, day of week, and a subtle 12h/24h indicator

local now = time_now()

return {
  data = {
    time = time_format(now, "%H:%M"),
    seconds = time_format(now, "%S"),
    date = time_format(now, "%d %b %Y"),
    day = time_format(now, "%A"),
    is_pm = time_format(now, "%I") ~= time_format(now, "%H"),
    -- Layout
    width = layout.width,
    height = layout.height,
    scale = layout.scale,
    -- Font sizes (scaled)
    font_time = scale_font(120),
    font_seconds = scale_font(36),
    font_date = scale_font(28),
    font_day = scale_font(32),
    font_ampm = scale_font(20),
    -- Positions (scaled)
    time_y = scale_pixel(280),
    seconds_x = layout.center_x,
    seconds_y = scale_pixel(320),
    date_y = scale_pixel(380),
    day_y = scale_pixel(430),
    center_x = layout.center_x,
  },
  refresh_rate = 10, -- Refresh every 10 seconds
}
