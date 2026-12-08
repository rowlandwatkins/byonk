-- PA Announcement screen: provides the message text and layout coordinates.
-- `params` is a global table provided by the Byonk runtime.

local message = params.message or ""

-- Layout: message centered in the viewport, with a header bar.
local W = 800
local H = 480

local layout = {
    header_y = 40,
    message_x = W / 2,
    message_y = H / 2,
    message_max_width = W - 80,
    message_font_size = 48,
    message_font = "Inter",
    message_color = "#FFFFFF",
    bg_color = "#1a1a2e",
    header_color = "#e94560",
    header_text = "PA ANNOUNCEMENT",
    header_font_size = 24,
    header_font = "Inter",
}

return {
    data = {
        message = message,
        layout = layout,
    },
}
