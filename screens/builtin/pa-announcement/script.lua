-- PA Announcement screen: provides the wrapped message text + layout.
--
-- The message is word-wrapped to fit the screen so long announcements don't
-- overflow. The wrapping is character-count based (SVG has no auto-wrap and
-- the Lua runtime exposes no font-metrics function): we estimate the average
-- glyph width as ~0.52x the font size for the Inter 600 face, then break the
-- text into lines that stay under the max width. If the resulting block is
-- taller than the available area, the font size is stepped down and the text
-- re-wrapped until it fits (or the minimum size is reached).

local message = (params.message or ""):gsub("%s+", " "):gsub("^%s+", ""):gsub("%s+$", "")

local W = 800
local H = 480

-- The message area: below the 60px header, inside the 10px border, with a
-- little padding. Leaves room for the header and keeps the text off the edges.
local AREA_TOP = 90
local AREA_BOTTOM = H - 30
local AREA_HEIGHT = AREA_BOTTOM - AREA_TOP
local MAX_WIDTH = W - 100          -- 700px of usable width
local MARGIN_X = W / 2            -- centred

local MIN_FONT = 20
local MAX_FONT = 48
local LINE_SPACING = 1.25         -- line-height multiplier (em)

-- Estimate how many characters fit on one line at a given font size.
local function chars_per_line(font_size)
    local avg_glyph = font_size * 0.52
    return math.max(1, math.floor(MAX_WIDTH / avg_glyph))
end

-- Word-wrap `text` into lines no longer than `cpl` characters. A single word
-- longer than `cpl` is hard-broken.
local function wrap(text, cpl)
    local lines = {}
    local current = ""
    for word in text:gmatch("%S+") do
        if #word > cpl then
            -- Flush the current line, then hard-break the long word.
            if current ~= "" then
                lines[#lines + 1] = current
                current = ""
            end
            for i = 1, #word do
                local chunk = word:sub(i, i + cpl - 1)
                if i == 1 then
                    current = chunk
                else
                    lines[#lines + 1] = current
                    current = chunk
                end
            end
        elseif current == "" then
            current = word
        elseif #current + 1 + #word <= cpl then
            current = current .. " " .. word
        else
            lines[#lines + 1] = current
            current = word
        end
    end
    if current ~= "" then
        lines[#lines + 1] = current
    end
    if #lines == 0 then
        lines[1] = ""
    end
    return lines
end

-- Pick the largest font size (down to MIN_FONT) whose wrapped block fits the
-- area height.
local font_size = MAX_FONT
local lines = {}
while font_size >= MIN_FONT do
    lines = wrap(message, chars_per_line(font_size))
    local block_height = #lines * font_size * LINE_SPACING
    if block_height <= AREA_HEIGHT or font_size == MIN_FONT then
        break
    end
    font_size = font_size - 4
end

local line_height = font_size * LINE_SPACING
-- Centre the block vertically in the area: the first line's baseline sits
-- (block_height - line_height) / 2 below the area top, plus one cap-height so
-- the text (not its line box) is optically centred.
local first_baseline = AREA_TOP + (AREA_HEIGHT - #lines * line_height) / 2 + font_size * 0.8

return {
    data = {
        message = message,
        lines = lines,
        font_size = font_size,
        line_height = line_height,
        first_baseline = first_baseline,
        margin_x = MARGIN_X,
        area_top = AREA_TOP,
        area_bottom = AREA_BOTTOM,
    },
}
