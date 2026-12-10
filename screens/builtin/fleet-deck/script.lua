-- Fleet Roll-Call screen.
--
-- The fleet deck is rendered **in-process** by the kiosk image endpoint
-- (`render_fleet_kiosk`), which fills the template's `data.*` with the live
-- roll-call (the target device's current screen, its name, the device count).
-- It does not run this script: a fleet slide's content is another device's
-- live render, computed server-side, not something a Lua script could produce
-- without an HTTP loopback back into byonk itself (a nested render + an auth
-- question).
--
-- This script exists so the screen passes byonk's "a screen needs a
-- script.lua" validation, and so a fleet screen opened in the **editor
-- preview** (which does run scripts) renders something sensible: a placeholder
-- that says the live roll-call only works on a kiosk, not in the authoring
-- preview. The kiosk path ignores this script entirely.

return {
    data = {
        is_empty = true,
        slide_image = "",
        device_name = "Preview only",
        device_count = 0,
        slide_position = 0,
    },
    refresh_rate = 30,
}
