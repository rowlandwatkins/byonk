"""Deck entities — slide sensor and navigation buttons for deck devices."""
from __future__ import annotations

import logging

from homeassistant.components.button import ButtonEntity
from homeassistant.components.sensor import SensorEntity
from homeassistant.helpers.entity_platform import AddEntitiesCallback

from .api import ByonkApiError
from .coordinator import ByonkConfigEntry, ByonkCoordinator, ByonkDeckCoordinator
from .entity import ByonkDeviceEntity

_LOGGER = logging.getLogger(__name__)


def _is_deck_entry(entry: ByonkConfigEntry) -> bool:
    """Whether this device entry's screen is a deck.

    The hub coordinator's first refresh has run before platform setup, so the
    screens list is populated. A device whose screen is not a deck (or has no
    screen) gets no deck entities.
    """
    coordinator: ByonkCoordinator = entry.runtime_data
    if coordinator is None or coordinator.deck is None:
        return False
    data = coordinator.data
    if data is None:
        return False
    return bool(data.is_deck_screen(_device_screen_ref(data, entry.data["device_key"])))


def _device_screen_ref(data, key: str) -> str | None:
    for d in data.devices:
        if d.get("key") == key:
            return d.get("screen")
    return None


def setup_deck_buttons(entry: ByonkConfigEntry, async_add_entities: AddEntitiesCallback) -> None:
    """Add the deck navigation buttons to `async_add_entities` if this device is a deck."""
    if not _is_deck_entry(entry):
        return
    key = entry.data["device_key"]
    coordinator: ByonkCoordinator = entry.runtime_data
    async_add_entities(
        [
            ByonkDeckButton(coordinator, key, "next", "deck_next"),
            ByonkDeckButton(coordinator, key, "previous", "deck_previous"),
        ]
    )


def setup_deck_sensor(entry: ByonkConfigEntry, async_add_entities: AddEntitiesCallback) -> None:
    """Add the deck slide sensor to `async_add_entities` if this device is a deck."""
    if not _is_deck_entry(entry):
        return
    key = entry.data["device_key"]
    coordinator: ByonkCoordinator = entry.runtime_data
    async_add_entities([ByonkDeckSlideSensor(coordinator, key)])


class ByonkDeckEntity(ByonkDeviceEntity):
    """Base for deck entities, bound to the fast deck coordinator.

    `ByonkDeviceEntity.__init__(coordinator, key)` forwards to
    `CoordinatorEntity.__init__` with whatever coordinator we pass — here the
    deck coordinator, whose data (`{key: position}`) is the live source. The
    hub coordinator only supplied the deck *type* at setup time.
    """

    def __init__(self, deck: ByonkDeckCoordinator, key: str) -> None:
        super().__init__(deck, key)
        self._deck = deck

    @property
    def available(self) -> bool:
        # `self.device` (from `ByonkDeviceEntity`) reads the *deck* coordinator's
        # data, which is `{key: position}` — not the device list — so it is always
        # None here. Availability is instead: the deck coordinator is healthy and
        # has a live position for this device (the device is on a deck and byonk
        # answered its poll). A deck device whose poll failed is unavailable.
        return self._deck is not None and self._deck_state() is not None

    def _deck_state(self) -> dict | None:
        data = self.coordinator.data
        if not data:
            return None
        return data.get(self._key)


class ByonkDeckSlideSensor(ByonkDeckEntity, SensorEntity):
    """Current slide name of a deck device (e.g. "revenue").

    `native_value` is the slide name for a human-readable state; the index and
    count are exposed via extra state attributes for automations.
    """

    _attr_translation_key = "deck_slide"

    def __init__(self, coordinator: ByonkCoordinator, key: str) -> None:
        super().__init__(coordinator.deck, key)
        self._attr_unique_id = f"{key}_deck_slide"

    @property
    def native_value(self) -> str | None:
        state = self._deck_state()
        return state.get("slide_name") if state else None

    @property
    def extra_state_attributes(self) -> dict:
        state = self._deck_state()
        if not state:
            return {}
        return {
            "slide_index": state.get("slide_index"),
            "slide_count": state.get("slide_count"),
        }


class ByonkDeckButton(ByonkDeckEntity, ButtonEntity):
    """A single deck navigation action (next / previous) for one device."""

    _attr_translation_key: str
    _direction: str

    def __init__(
        self,
        coordinator: ByonkCoordinator,
        key: str,
        direction: str,
        translation_key: str,
    ) -> None:
        super().__init__(coordinator.deck, key)
        self._direction = direction
        self._attr_translation_key = translation_key
        self._attr_unique_id = f"{key}_{translation_key}"

    async def async_press(self) -> None:
        try:
            await self.coordinator.client.async_navigate_device_deck(
                self._key, self._direction
            )
        except ByonkApiError as err:
            _LOGGER.warning(
                "deck navigate %s for %s failed: %s", self._direction, self._key, err
            )
            return
        # Reflect the new position promptly rather than waiting for the next 5s poll.
        await self.coordinator.async_request_refresh()
