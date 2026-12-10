-- Labrador Club Clock screen
--
-- Layout (800×480):
--   Top-left:   time (clock)
--   Top-right:  date + day of week (stacked, right-aligned)
--   Centre:     dog silhouette + club name (upper-middle)
--   Bottom-left:  FDS logo (raised above the kiosk ticker)
--   Bottom-right: RKC logo  (raised above the kiosk ticker)
--
-- The kiosk ticker (when shown) overlays the bottom of the rendered image.
-- Its CSS height is 5rem; at a 1:1 render (480px tall) that's 80 screen
-- units, covering the bottom ~1/6 of the screen. The logos are placed with
-- their bottom edges above y=390 so they sit clear of the ticker even when
-- the image is letterboxed (which makes the 5rem bar cover more screen
-- units).
local now = time_now()

local w = layout.width
local h = layout.height
local s = layout.scale

-- Bottom logos, raised above the doubled ticker. The kiosk ticker overlays the
-- bottom of the rendered image (5rem CSS; at a 1:1 render that's 80 screen
-- units). The logos' bottom edges sit at h*0.75 — clear of the bar on a 16:9
-- kiosk display (no letterboxing) and still clear with moderate letterboxing.
-- FDS: wide logo (120×43 aspect), bottom-left. RKC: taller logo (120×102
-- aspect), bottom-right. Compute the derived sizes before building the table
-- (Lua can't reference a table field by short name while building it).
-- LOGO_BOTTOM is the logos' bottom edge, in screen units. h*0.82 ≈ 392 on a
-- 480-tall screen — 32 units (2rem) below the original h*0.75, nudging the
-- logos down toward the ticker's soft top fade.
local LOGO_BOTTOM = h * 0.82
local fds_w = w * 0.15
local fds_h = fds_w * 43.0 / 120.0
local rkc_w = w * 0.13
local rkc_h = rkc_w * 102.0 / 120.0

return {
  data = {
    time = time_format(now, "%H:%M"),
    date = time_format(now, "%d %b %Y"),
    day = time_format(now, "%A"),
    -- Layout
    width = w,
    height = h,
    center_x = w / 2,
    -- Margins (left/right) for the top time/date and the bottom logos.
    margin = w * 0.04,
    -- Time (clock): top-left.
    time_x = w * 0.04,
    time_y = h * 0.16,
    -- Date + day: top-right (right-aligned). The date's top is flush with the
    -- clock's top: the clock is 52px, the date 24px, so the date's baseline
    -- sits ~22 units above the clock's baseline (their cap-height difference)
    -- to line up their tops.
    date_x = w * 0.96,
    date_y = h * 0.11,
    day_y = h * 0.20,
    -- Dog: centre of the upper-middle (shifted down slightly to clear the top
    -- time/date row).
    dog_x = w * 0.50,
    dog_y = h * 0.26,  -- 3rem above the original h*0.36 (5rem up, 2rem back down)
    dog_scale = h / 480.0 * 0.78,
    -- Scaled font sizes.
    font_time = scale_font(52),
    font_date = scale_font(24),
    font_day = scale_font(20),
    font_club = scale_font(28),
    -- Club name (below the dog), raised 3rem (48 units) with the dog.
    -- Four lines: the club name (2 lines, h*0.08 apart) + a 3rem (48 unit) gap
    -- + the event details (2 lines, h*0.08 apart).
    club_y1 = h * 0.44,
    club_y2 = h * 0.52,
    event_y1 = h * 0.70,  -- 3rem of white space below the club name
    event_y2 = h * 0.78,
    -- Bottom logos (sizes + common bottom edge computed above).
    fds_w = fds_w,
    fds_h = fds_h,
    fds_x = w * 0.04,
    fds_y = LOGO_BOTTOM - fds_h,  -- bottom edge at h*0.75 (above the ticker)
    rkc_w = rkc_w,
    rkc_h = rkc_h,
    rkc_x = w * 0.96 - rkc_w,
    rkc_y = LOGO_BOTTOM - rkc_h,  -- bottom edge at h*0.75 (above the ticker)
  },
  refresh_rate = 10,
}
