import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, cleanup, fireEvent } from "@testing-library/svelte";
import DeviceCard from "../src/lib/components/DeviceCard.svelte";
import { fleet } from "../src/lib/state/fleet.svelte.js";
import * as api from "../src/lib/api.js";
import * as kioskQr from "../src/lib/kiosk-qr.js";

beforeEach(() => {
  vi.restoreAllMocks();
  fleet.selected = null;
  fleet.deck = null;
  fleet.recovery = null;
  fleet.recoveryBusy = false;
  fleet.rerendering = null;
  fleet.previewV = 0;
});

afterEach(cleanup);

const baseDevice = {
  key: "AA:BB",
  mac: "AA:BB:CC:DD:EE:FF",
  name: "Kitchen",
  registered: true,
  reserved: false,
  last_seen: new Date(Date.now() - 10_000).toISOString(),
  online: true,
  battery_voltage: 3.9,
  rssi: -50,
  refresh: 60,
};

describe("DeviceCard render-error display (Fleet Phase 2)", () => {
  it("flags a device whose render failed with an error badge and a re-render button", () => {
    const device = { ...baseDevice, last_error: "script error: boom", last_error_at: "2026-12-05T11:00:00Z" };
    render(DeviceCard, { props: { device } });

    // The card carries a "render error" badge (distinct from pending/offline).
    const badge = screen.getByText(/render error/i);
    expect(badge).toBeTruthy();
    // The error message is carried (in full) as the title of the badge and the
    // banner; at least one element must expose it.
    expect(screen.getAllByTitle("script error: boom").length).toBeGreaterThan(0);
    // The re-render action is present.
    const reRender = screen.getByRole("button", { name: /re-render/i });
    expect(reRender).toBeTruthy();
  });

  it("shows no render-error badge or banner for a device that renders cleanly", () => {
    render(DeviceCard, { props: { device: baseDevice } });
    expect(screen.queryByText(/render error/i)).toBeNull();
  });

  it("clicking re-render calls the fleet re-render action for the device", async () => {
    const device = { ...baseDevice, last_error: "script error: boom" };
    const reRender = vi.spyOn(fleet, "reRender").mockResolvedValue();
    render(DeviceCard, { props: { device } });

    await fireEvent.click(screen.getByRole("button", { name: /re-render/i }));
    expect(reRender).toHaveBeenCalledWith("AA:BB");
  });

  it("a pending (unconfigured) device shows no re-render button", () => {
    const pending = { ...baseDevice, registered: false, last_seen: null, online: false };
    render(DeviceCard, { props: { device: pending } });
    expect(screen.queryByRole("button", { name: /re-render/i })).toBeNull();
  });
});

describe("DeviceCard kiosk display (virtual device)", () => {
  // The QR is generated client-side via `qrcode.toDataURL` (canvas); mock it
  // so the test is deterministic and does not depend on a canvas implementation.
  beforeEach(() => {
    vi.spyOn(kioskQr, "kioskQrDataUrl").mockResolvedValue("data:image/png;base64,QR");
  });

  it("shows a virtual badge, the kiosk URL, and a QR for a kiosk device", async () => {
    const kiosk = {
      ...baseDevice,
      key: "kiosk-livingroom",
      mac: "kiosk-livingroom",
      name: "Living Room TV",
      kind: "kiosk",
      token: "livingroom-token",
    };
    render(DeviceCard, { props: { device: kiosk } });

    // The "virtual" badge distinguishes it from a physical panel.
    expect(screen.getByText(/virtual/i)).toBeTruthy();
    // The kiosk URL is shown (and the QR generator was asked for it).
    await vi.waitFor(() => expect(kioskQr.kioskQrDataUrl).toHaveBeenCalled());
    const link = screen.getByRole("link");
    expect(link.getAttribute("href")).toContain("/k/livingroom-token");
  });

  it("shows no virtual badge or QR for a physical device", () => {
    const physical = { ...baseDevice, kind: "physical" };
    render(DeviceCard, { props: { device: physical } });
    expect(screen.queryByText(/virtual/i)).toBeNull();
    // No QR img (the QR data URL is never generated for a non-kiosk device).
    expect(kioskQr.kioskQrDataUrl).not.toHaveBeenCalled();
  });

  it("a kiosk device with no token shows the badge but no URL/QR", () => {
    const kiosk = { ...baseDevice, key: "kiosk-x", mac: "kiosk-x", kind: "kiosk" };
    render(DeviceCard, { props: { device: kiosk } });
    expect(screen.getByText(/virtual/i)).toBeTruthy();
    expect(kioskQr.kioskQrDataUrl).not.toHaveBeenCalled();
  });

  it("shows an auto-advance badge with the cadence for a kiosk deck that auto-advances", () => {
    const kiosk = {
      ...baseDevice,
      key: "kiosk-tv",
      mac: "kiosk-tv",
      kind: "kiosk",
      token: "tv-token",
      auto_advance: 10,
    };
    render(DeviceCard, { props: { device: kiosk } });
    // The badge shows the cadence ("auto · 10s ✕"); the virtual badge is still there.
    expect(screen.getByText(/auto/i)).toBeTruthy();
    expect(screen.getByText(/auto · 10s/)).toBeTruthy();
    expect(screen.getByText(/virtual/i)).toBeTruthy();
  });

  it("shows an 'auto off' toggle for a kiosk without auto_advance", () => {
    const kiosk = {
      ...baseDevice,
      key: "kiosk-tv",
      mac: "kiosk-tv",
      kind: "kiosk",
      token: "tv-token",
    };
    render(DeviceCard, { props: { device: kiosk } });
    // The toggle is always present on a kiosk; when off it reads "auto off".
    expect(screen.getByText("auto off")).toBeTruthy();
    expect(screen.getByText(/virtual/i)).toBeTruthy();
  });

  it("shows no auto-advance badge for a physical device even with auto_advance set", () => {
    const physical = { ...baseDevice, kind: "physical", auto_advance: 5 };
    render(DeviceCard, { props: { device: physical } });
    expect(screen.queryByText(/auto/i)).toBeNull();
  });

  it("clicking the auto toggle on a kiosk that is ON calls toggleAutoAdvance(key, true)", () => {
    const kiosk = {
      ...baseDevice,
      key: "kiosk-tv",
      mac: "kiosk-tv",
      kind: "kiosk",
      token: "tv-token",
      auto_advance: 10,
    };
    const toggleSpy = vi.fn();
    const origToggle = fleet.toggleAutoAdvance.bind(fleet);
    fleet.toggleAutoAdvance = toggleSpy;
    try {
      render(DeviceCard, { props: { device: kiosk } });
      const btn = screen.getByText(/auto · 10s/);
      fireEvent.click(btn);
      expect(toggleSpy).toHaveBeenCalledTimes(1);
      expect(toggleSpy).toHaveBeenCalledWith("kiosk-tv", true);
    } finally {
      fleet.toggleAutoAdvance = origToggle;
    }
  });

  it("clicking the auto toggle on a kiosk that is OFF calls toggleAutoAdvance(key, false)", () => {
    const kiosk = {
      ...baseDevice,
      key: "kiosk-tv",
      mac: "kiosk-tv",
      kind: "kiosk",
      token: "tv-token",
    };
    const toggleSpy = vi.fn();
    const origToggle = fleet.toggleAutoAdvance.bind(fleet);
    fleet.toggleAutoAdvance = toggleSpy;
    try {
      render(DeviceCard, { props: { device: kiosk } });
      const btn = screen.getByText("auto off");
      fireEvent.click(btn);
      expect(toggleSpy).toHaveBeenCalledTimes(1);
      expect(toggleSpy).toHaveBeenCalledWith("kiosk-tv", false);
    } finally {
      fleet.toggleAutoAdvance = origToggle;
    }
  });
});
