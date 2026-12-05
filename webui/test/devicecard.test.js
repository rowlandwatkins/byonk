import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, cleanup, fireEvent } from "@testing-library/svelte";
import DeviceCard from "../src/lib/components/DeviceCard.svelte";
import { fleet } from "../src/lib/state/fleet.svelte.js";
import * as api from "../src/lib/api.js";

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
    const pending = { ...baseDevice, registered: false, last_seen: null };
    render(DeviceCard, { props: { device: pending } });
    expect(screen.queryByRole("button", { name: /re-render/i })).toBeNull();
  });
});
