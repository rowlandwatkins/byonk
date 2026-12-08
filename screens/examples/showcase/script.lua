-- Showcase Deck screen
-- Demonstrates CSS animations within SVG slides + GSAP crossfade between slides.

local slide = params.slide or "welcome"
local idx = params.slide_index or 0
local count = params.slide_count or 5

local titles = {
  welcome = "Showcase",
  crossfade = "Crossfade",
  pulse = "Pulse",
  rotate = "Rotate",
  fin = "Fin",
}

local subtitles = {
  welcome = "GSAP-powered kiosk transitions",
  crossfade = "Two-layer image stack, 300ms fade",
  pulse = "CSS keyframes within the SVG",
  rotate = "Transform animations on load",
  fin = "Thank you",
}

-- Background colors per slide
local bgs = {
  welcome = "#1a1a2e",
  crossfade = "#0f3460",
  pulse = "#16213e",
  rotate = "#533483",
  fin = "#1a1a2e",
}

-- Accent colors per slide
local accents = {
  welcome = "#e94560",
  crossfade = "#4fc3f7",
  pulse = "#4fc3f7",
  rotate = "#e94560",
  fin = "#e94560",
}

return {
  data = {
    slide = slide,
    index = idx,
    count = count,
    title = titles[slide] or slide,
    subtitle = subtitles[slide] or "",
    bg = bgs[slide] or "#1a1a2e",
    accent = accents[slide] or "#e94560",
    -- Progress dots
    progress_dots = (function()
      local dots = {}
      for i = 1, count do
        local idx0 = i - 1
        local cx = idx0 * 20 - (count - 1) * 15
        table.insert(dots, { filled = (idx0 == idx), cx = cx })
      end
      return dots
    end)(),
    -- Layout
    width = layout.width,
    height = layout.height,
    scale = layout.scale,
    font_title = scale_font(56),
    font_subtitle = scale_font(24),
    font_footer = scale_font(14),
    title_y = scale_pixel(210),
    subtitle_y = scale_pixel(280),
    footer_y = layout.height - scale_pixel(30),
    center_x = layout.center_x,
    -- Animation params (used by CSS in the SVG)
    anim_delay = 0.1,
  },
  refresh_rate = 2,
}
