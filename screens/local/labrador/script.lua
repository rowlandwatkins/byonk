-- Labrador Club Clock screen
local now = time_now()

local w = layout.width
local h = layout.height
local s = layout.scale

return {
  data = {
    time = time_format(now, "%H:%M"),
    date = time_format(now, "%d %b %Y"),
    day = time_format(now, "%A"),
    -- Layout
    width = w,
    height = h,
    center_x = w / 2,
    -- Dog: centre of the upper portion
    dog_x = w * 0.50,
    dog_y = h * 0.30,
    dog_scale = h / 480.0 * 0.85,
    -- Scaled font sizes
    font_time = scale_font(48),
    font_date = scale_font(26),
    font_day = scale_font(22),
    font_club = scale_font(30),
    -- Positions
    club_y1 = h * 0.54,
    club_y2 = h * 0.62,
    time_y = h * 0.75,
    date_y = h * 0.83,
    day_y = h * 0.91,
  },
  refresh_rate = 10,
}
