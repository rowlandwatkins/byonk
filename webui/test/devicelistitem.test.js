import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, cleanup, fireEvent } from "@testing-library/svelte";
import DeviceListItem from "../src/lib/components/DeviceListItem.svelte";
import { fleet } from "../src/lib/state/fleet.svelte.js";
import * as kioskQr from "../src/lib/kiosk-qr.js";

beforeEach(() => {
  vi.restoreAllMocks();
  vi.spyOn(kioskQr, "kioskQrDataUrl").mockResolvedValue("data:image/png;base64,QR");
  fleet.selected = null;
});

afterEach(cleanup);

const baseDevice = {
  key: "AA:BB",
  mac: "AA:BB:CC:DD:EE:FF",
  name: "Kitchen",
  registered: true,
  reserved: false,
  kind: "physical",
  last_seen: new Date(Date.now() - 10_000).toISOString(),
};

describe("DeviceListItem (Fleet master list)", () => {
  it("renders the name, MAC, and an online dot for a registered physical device", () => {
    render(DeviceListItem, { props: { device: { ...baseDevice } } });
    expect(screen.getByText("Kitchen")).toBeTruthy();
    expect(screen.getByText("AA:BB:CC:DD:EE:FF")).toBeTruthy();
  });

  it("shows an 'error' badge when the device's last render failed", () => {
    render(DeviceListItem, {
      props: { device: { ...baseDevice, last_error: "script error: boom" } },
    });
    expect(screen.getByText("error")).toBeTruthy();
  });

  it("shows a 'pending' badge for an unconfigured device", () => {
    render(DeviceListItem, {
      props: { device: { ...baseDevice, registered: false, name: null } },
    });
    expect(screen.getByText("pending")).toBeTruthy();
  });

  it("shows an 'offline' badge for a registered but stale device", () => {
    // No `refresh` field → the offline check uses the 5-minute fallback, and a
    // device is online while last_seen is within 3× that (15 min). 30 min ago
    // is well outside, so the device reads as offline.
    const stale = {
      ...baseDevice,
      last_seen: new Date(Date.now() - 30 * 60 * 1000).toISOString(),
    };
    render(DeviceListItem, { props: { device: stale } });
    expect(screen.getByText("offline")).toBeTruthy();
  });

  it("shows a 'kiosk' badge and a QR thumbnail for a virtual display", async () => {
    const kiosk = {
      ...baseDevice,
      kind: "kiosk",
      name: "Deck Kiosk",
      token: "deck-7c3b",
    };
    render(DeviceListItem, { props: { device: kiosk } });
    expect(await screen.findByText("kiosk")).toBeTruthy();
    // The QR thumbnail appears once the (mocked) data URL resolves.
    expect(await screen.findByAltText("QR code for Deck Kiosk")).toBeTruthy();
  });

  it("does not show a QR for a physical device", () => {
    render(DeviceListItem, { props: { device: { ...baseDevice } } });
    expect(screen.queryByAltText(/QR code/)).toBeNull();
  });

  it("selects the device on click when it is not already selected", async () => {
    const selectSpy = vi.spyOn(fleet, "select").mockImplementation(async () => {});
    render(DeviceListItem, { props: { device: { ...baseDevice } } });
    const row = screen.getByRole("button", { name: "Select Kitchen" });
    await fireEvent.click(row);
    expect(selectSpy).toHaveBeenCalledWith("AA:BB");
  });

  it("does not toggle (does not call select) when clicking the already-selected device", async () => {
    const selectSpy = vi.spyOn(fleet, "select").mockImplementation(async () => {});
    fleet.selected = "AA:BB";
    render(DeviceListItem, { props: { device: { ...baseDevice } } });
    const row = screen.getByRole("button", { name: "Select Kitchen" });
    await fireEvent.click(row);
    expect(selectSpy).not.toHaveBeenCalled();
  });

  it("marks the selected row with aria-pressed=true", () => {
    fleet.selected = "AA:BB";
    render(DeviceListItem, { props: { device: { ...baseDevice } } });
    expect(screen.getByRole("button", { name: "Select Kitchen" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
  });
});
