import { describe, it, expect, beforeEach, vi } from "vitest";
import { fleet } from "../src/lib/state/fleet.svelte.js";
import * as api from "../src/lib/api.js";

beforeEach(() => {
  vi.restoreAllMocks();
  fleet.devices = [];
  fleet.repos = [];
  fleet.error = null;
  fleet.loaded = false;
  fleet.selected = null;
  fleet.deck = null;
  fleet.recovery = null;
  fleet.previewV = 0;
  fleet.rerendering = null;
  vi.useRealTimers();
});

describe("fleet state", () => {
  it("uses the server-provided online flag for online/offline/pending counts", () => {
    const now = Date.now();
    fleet.devices = [
      // Server says online, even though this fixture's timestamp is old: the
      // client must not re-derive its own threshold.
      { key: "a", mac: "AA", registered: true, online: true, last_seen: new Date(now - 3_600_000).toISOString(), refresh: 5, battery_voltage: null, rssi: null, name: null },
      // Server says offline despite a fresh-looking fixture timestamp.
      { key: "b", mac: "BB", registered: true, online: false, last_seen: new Date(now - 10_000).toISOString(), battery_voltage: null, rssi: null, name: null },
      // never seen -> not online
      { key: "c", mac: "CC", registered: true, online: false, last_seen: null, battery_voltage: null, rssi: null, name: null },
      // pending (unconfigured)
      { key: "d", mac: "DD", registered: false, online: false, last_seen: null, battery_voltage: null, rssi: null, name: null },
    ];
    expect(fleet.onlineCount).toBe(1);
    expect(fleet.offlineCount).toBe(1); // only b: seen but offline
    expect(fleet.pendingCount).toBe(1); // d
  });

  it("maps battery voltage to a coarse percent, clamped", () => {
    expect(fleet.batteryPct(null)).toBeNull();
    expect(fleet.batteryPct(4.2)).toBe(100);
    expect(fleet.batteryPct(3.0)).toBe(0);
    expect(fleet.batteryPct(3.6)).toBe(50);
    // Clamped to the window.
    expect(fleet.batteryPct(5.0)).toBe(100);
    expect(fleet.batteryPct(2.0)).toBe(0);
  });

  it("loadDevices populates the list and clears an error", async () => {
    vi.spyOn(api, "listFleetDevices").mockResolvedValue([{ key: "x" }]);
    fleet.error = { op: "old", message: "x" };
    await fleet.loadDevices();
    expect(fleet.devices).toEqual([{ key: "x" }]);
    expect(fleet.loaded).toBe(true);
    expect(fleet.error).toBeNull();
  });

  it("loadDevices records a failure in error", async () => {
    vi.spyOn(api, "listFleetDevices").mockRejectedValue(new Error("boom"));
    await fleet.loadDevices();
    expect(fleet.error).toEqual({ op: "devices", message: "boom" });
    expect(fleet.loaded).toBe(false);
  });

  it("loadRepos reads the repos array from the screen-repos payload", async () => {
    vi.spyOn(api, "listScreenRepos").mockResolvedValue({ repos: [{ handle: "local", status: "ready" }] });
    await fleet.loadRepos();
    expect(fleet.repos).toEqual([{ handle: "local", status: "ready" }]);
  });

  it("select expands a device and fetches its deck", async () => {
    vi.spyOn(api, "fleetDeckStatus").mockResolvedValue({ is_deck: true, slide_index: 0, slide_count: 3 });
    await fleet.select("a");
    expect(fleet.selected).toBe("a");
    expect(fleet.deck).toEqual({ is_deck: true, slide_index: 0, slide_count: 3 });
    // Selecting again collapses; an in-flight refresh for the old device must
    // not overwrite the cleared state.
    await fleet.select("a");
    expect(fleet.selected).toBe(null);
    expect(fleet.deck).toBe(null);
  });

  it("navigate posts a direction and bumps the preview version", async () => {
    const navigate = vi.spyOn(api, "fleetDeckNavigate").mockResolvedValue({ is_deck: true, slide_index: 1 });
    const before = fleet.previewV;
    // Set selected directly (not via select(), which arms a deck-poll timer
    // that would race the assertion).
    fleet.selected = "a";
    await fleet.navigate("next");
    expect(navigate).toHaveBeenCalledWith("a", "next");
    expect(fleet.deck).toEqual({ is_deck: true, slide_index: 1 });
    expect(fleet.previewV).toBeGreaterThan(before);
  });

  it("startRecovery calls the recover start api and tracks the session", async () => {
    const start = vi.spyOn(api, "fleetRecoverStart").mockResolvedValue({ active: true, total: 10, done: 0, remaining: 10 });
    // The background progress poll reads this; make it inactive so the bounded
    // loop exits after one tick.
    vi.spyOn(api, "fleetRecoverStatus").mockResolvedValue({ active: false });
    await fleet.startRecovery("a", 3);
    expect(start).toHaveBeenCalledWith("a", 3);
    // The start response is reflected immediately (the background poll is not
    // awaited, so this is synchronous-after-start).
    expect(fleet.recovery).toMatchObject({ active: true, total: 10 });
  });

  it("reFetchRepo calls update and refreshes the repo list", async () => {
    const update = vi.spyOn(api, "updateScreenRepo").mockResolvedValue(null);
    vi.spyOn(api, "listScreenRepos").mockResolvedValue({ repos: [{ handle: "local", status: "ready" }] });
    await fleet.reFetchRepo("local");
    expect(update).toHaveBeenCalledWith("local");
    expect(fleet.repos).toEqual([{ handle: "local", status: "ready" }]);
  });
});

describe("fleet re-render (Phase 2)", () => {
  it("reRender forces a preview re-render, bumps the thumbnail, and refreshes the list", async () => {
    const preview = vi.spyOn(api, "fleetPreview").mockResolvedValue({ png: 0 });
    vi.spyOn(api, "listFleetDevices").mockResolvedValue([]);
    const before = fleet.previewV;
    await fleet.reRender("a");
    expect(preview).toHaveBeenCalledWith("a", { force: true });
    expect(fleet.previewV).toBe(before + 1);
    // The spinner state is cleared when the re-render settles.
    expect(fleet.rerendering).toBeNull();
    expect(fleet.error).toBeNull();
  });

  it("reRender records a failure and clears the spinner", async () => {
    vi.spyOn(api, "fleetPreview").mockRejectedValue(new Error("nope"));
    vi.spyOn(api, "listFleetDevices").mockResolvedValue([]);
    await fleet.reRender("a");
    expect(fleet.rerendering).toBeNull();
    expect(fleet.error).toEqual({ op: "rerender", message: "nope" });
  });
});

describe("fleet new-kiosk form (Kiosk Phase 3)", () => {
  beforeEach(() => {
    fleet.kioskForm = { open: false, key: "", name: "", token: "", screen: "" };
    fleet.kioskBusy = false;
  });

  it("openKioskForm opens with a generated, URL-safe token", () => {
    fleet.openKioskForm();
    expect(fleet.kioskForm.open).toBe(true);
    // The generated token is non-empty, lowercase alphanumeric, no look-alikes
    // (0/O/1/I), and URL-safe (encodeURIComponent is a no-op for it).
    const t = fleet.kioskForm.token;
    expect(t).toMatch(/^[23456789abcdefghjkmnpqrstuvwxyz]+$/);
    expect(t.length).toBe(8);
    expect(encodeURIComponent(t)).toBe(t);
  });

  it("createKiosk POSTs a kind:kiosk device and refreshes the grid", async () => {
    const create = vi
      .spyOn(api, "createDevice")
      .mockResolvedValue({ key: "kiosk-tok", screen: "local/hello" });
    const list = vi.spyOn(api, "listFleetDevices").mockResolvedValue([
      { key: "kiosk-tok", kind: "kiosk", token: "tok" },
    ]);
    await fleet.createKiosk({
      key: "",
      name: "Living room",
      token: "tok",
      screen: "local/hello",
    });
    expect(create).toHaveBeenCalledWith({
      key: "kiosk-tok", // key derived from the token when left blank
      kind: "kiosk",
      token: "tok",
      screen: "local/hello",
      name: "Living room",
    });
    expect(list).toHaveBeenCalled(); // the grid re-reads so the new card appears
    expect(fleet.kioskForm.open).toBe(false);
    expect(fleet.error).toBeNull();
    expect(fleet.kioskBusy).toBe(false);
  });

  it("createKiosk rejects a missing token or screen without POSTing", async () => {
    const create = vi.spyOn(api, "createDevice");
    await fleet.createKiosk({ key: "", name: "x", token: "", screen: "local/hello" });
    expect(create).not.toHaveBeenCalled();
    expect(fleet.error?.message).toMatch(/token/);
    await fleet.createKiosk({ key: "", name: "x", token: "tok", screen: "" });
    expect(create).not.toHaveBeenCalled();
    expect(fleet.error?.message).toMatch(/screen/);
  });

  it("createKiosk records a failure and does not close the form", async () => {
    vi.spyOn(api, "createDevice").mockRejectedValue(new Error("409: duplicate"));
    fleet.kioskForm.open = true; // the form is open when the operator submits
    await fleet.createKiosk({ key: "", name: "x", token: "tok", screen: "local/hello" });
    expect(fleet.kioskForm.open).toBe(true); // stays open so the operator can fix it
    expect(fleet.error).toEqual({ op: "create-kiosk", message: "409: duplicate" });
    expect(fleet.kioskBusy).toBe(false);
  });
});
