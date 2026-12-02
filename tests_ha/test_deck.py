"""Tests for deck entities: slide sensor and navigation buttons."""
from tests_ha.conftest import (
    DECK_SCREEN,
    STATIC_SCREEN,
    make_device_entry,
    make_hub_entry,
)

DECK_KEY = "AA:BB:CC:DD:EE:FF"
STATIC_KEY = "11:22:33:44:55:66"


def _deck_device():
    return {
        "key": DECK_KEY,
        "registered": True,
        "model": "og",
        "screen": DECK_SCREEN["ref"],
        "dither": "atkinson",
        "panel": None,
        "battery_voltage": None,
        "rssi": None,
        "last_seen": None,
        "firmware_version": None,
    }


def _static_device():
    return {
        "key": STATIC_KEY,
        "registered": True,
        "model": "og",
        "screen": STATIC_SCREEN["ref"],
        "dither": "atkinson",
        "panel": None,
        "battery_voltage": None,
        "rssi": None,
        "last_seen": None,
        "firmware_version": None,
    }


async def _setup(hass, byonk, devices):
    byonk.devices = devices
    hub = make_hub_entry(hass)
    await hass.config_entries.async_setup(hub.entry_id)
    await hass.async_block_till_done()
    dev_entry = make_device_entry(hass, hub, DECK_KEY)
    await hass.config_entries.async_setup(dev_entry.entry_id)
    await hass.async_block_till_done()
    return hub, dev_entry


def _states(hass, domain):
    return [s for s in hass.states.async_all(domain)]


def _slide_sensor_id():
    # With `has_entity_name`, the entity_id is built from the translation *name*
    # ("Slide"), not the translation key ("deck_slide").
    return f"sensor.trmnl_{DECK_KEY.lower().replace(':', '_')}_slide"


async def test_deck_sensor_state(hass, byonk):
    byonk.deck_positions = {DECK_KEY: {"is_deck": True, "slide_index": 1, "slide_count": 3, "slide_name": "revenue"}}
    await _setup(hass, byonk, [_deck_device()])
    state = hass.states.get(_slide_sensor_id())
    assert state is not None, "deck slide sensor must exist"
    assert state.state == "revenue"
    assert state.attributes.get("slide_index") == 1
    assert state.attributes.get("slide_count") == 3


async def test_deck_buttons_exist(hass, byonk):
    await _setup(hass, byonk, [_deck_device()])
    btns = [s.entity_id for s in _states(hass, "button")]
    # Names come from the translations ("Next slide" / "Previous slide").
    assert any("next_slide" in n for n in btns), f"next slide button missing from {btns}"
    assert any("previous_slide" in n for n in btns), f"previous slide button missing from {btns}"


async def test_no_deck_entities_for_static_screen(hass, byonk):
    """A device whose screen is not a deck gets no deck entities."""
    hub = make_hub_entry(hass)
    byonk.devices = [_static_device()]
    await hass.config_entries.async_setup(hub.entry_id)
    await hass.async_block_till_done()
    dev_entry = make_device_entry(hass, hub, STATIC_KEY)
    await hass.config_entries.async_setup(dev_entry.entry_id)
    await hass.async_block_till_done()
    btns = [s.entity_id for s in _states(hass, "button")]
    sensors = [s.entity_id for s in _states(hass, "sensor")]
    assert not any("slide" in n for n in btns), f"deck buttons leaked for static device: {btns}"
    assert not any("_slide" in n for n in sensors), f"deck sensor leaked for static device: {sensors}"


async def test_deck_next_button_navigates(hass, byonk):
    byonk.deck_positions = {DECK_KEY: {"is_deck": True, "slide_index": 1, "slide_count": 3, "slide_name": "revenue"}}
    _hub, _dev_entry = await _setup(hass, byonk, [_deck_device()])
    next_btn = next(
        s for s in _states(hass, "button") if "next_slide" in s.entity_id
    )
    await hass.services.async_call(
        "button", "press", {"entity_id": next_btn.entity_id}, blocking=True
    )
    await hass.async_block_till_done()
    args, kwargs = byonk.deck_navigate.call_args
    assert args == (DECK_KEY, "next") or kwargs.get("direction") == "next"


async def test_deck_previous_button_navigates(hass, byonk):
    byonk.deck_positions = {DECK_KEY: {"is_deck": True, "slide_index": 1, "slide_count": 3, "slide_name": "revenue"}}
    await _setup(hass, byonk, [_deck_device()])
    prev_btn = next(
        s for s in _states(hass, "button") if "previous_slide" in s.entity_id
    )
    await hass.services.async_call(
        "button", "press", {"entity_id": prev_btn.entity_id}, blocking=True
    )
    await hass.async_block_till_done()
    args, kwargs = byonk.deck_navigate.call_args
    assert args == (DECK_KEY, "previous") or kwargs.get("direction") == "previous"


async def test_deck_sensor_available_when_deck_coordinator_ok(hass, byonk):
    byonk.deck_positions = {DECK_KEY: {"is_deck": True, "slide_index": 0, "slide_count": 3, "slide_name": "title"}}
    await _setup(hass, byonk, [_deck_device()])
    state = hass.states.get(_slide_sensor_id())
    assert state is not None
    assert state.state == "title"
    assert state.attributes.get("slide_index") == 0
