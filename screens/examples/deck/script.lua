-- Example Deck screen
-- Demonstrates deck navigation: params.slide, params.slide_index, params.slide_count

local slide = params.slide or "title"
local idx = params.slide_index or 0
local count = params.slide_count or 5

-- Slide-specific data
local titles = {
  title = "Example Deck",
  second = "Slide Two",
  third = "Slide Three",
  fourth = "Slide Four",
  thanks = "Thank You",
}

local subtitles = {
  title = "A byonk presentation",
  second = "Navigate with /api/deck/next",
  third = "Slide " .. (idx + 1) .. " of " .. count,
  fourth = "Use /api/deck/beginning to restart",
  thanks = "Press /api/deck/end to loop back",
}

return {
  data = {
    slide = slide,
    index = idx,
    count = count,
    title = titles[slide] or slide,
    subtitle = subtitles[slide] or "",
    -- Progress bar: filled dots for current position
    progress_dots = (function()
      local dots = {}
      for i = 1, count do
        if i - 1 == idx then
          table.insert(dots, "filled")
        else
          table.insert(dots, "empty")
        end
      end
      return dots
    end)(),
    -- Layout
    width = layout.width,
    height = layout.height,
    scale = layout.scale,
    font_title = scale_font(48),
    font_subtitle = scale_font(24),
    font_footer = scale_font(14),
    title_y = scale_pixel(200),
    subtitle_y = scale_pixel(280),
    footer_y = layout.height - scale_pixel(30),
    center_x = layout.center_x,
  },
  -- Decks always re-poll quickly; the actual refresh is controlled by
  -- the DeckRegistry and the /api/deck/* navigation endpoints.
  refresh_rate = 2,
}
