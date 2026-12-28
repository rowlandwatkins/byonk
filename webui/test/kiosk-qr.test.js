import { afterEach, describe, expect, it, vi } from "vitest";
import { kioskUrlForToken } from "../src/lib/kiosk-qr.js";

afterEach(() => vi.unstubAllGlobals());

function useLocation(location) {
  vi.stubGlobal("location", location);
}

describe("kioskUrlForToken", () => {
  it("keeps the direct Byonk origin outside Home Assistant", () => {
    useLocation({
      origin: "http://192.168.1.20:3000",
      hostname: "192.168.1.20",
      pathname: "/dev/",
    });
    expect(kioskUrlForToken("kiosk token")).toBe(
      "http://192.168.1.20:3000/k/kiosk%20token",
    );
  });

  it("uses the direct add-on port under HA ingress without leaking its credential", () => {
    useLocation({
      origin: "https://ha.example:8123",
      hostname: "ha.example",
      pathname: "/api/hassio_ingress/private-ingress-token/dev/",
    });
    const url = kioskUrlForToken("kiosk-token");
    expect(url).toBe("http://ha.example:3000/k/kiosk-token");
    expect(url).not.toContain("private-ingress-token");
    expect(url).not.toContain("8123");
    expect(url).not.toContain("hassio_ingress");
  });

  it("brackets an IPv6 HA host when constructing the direct URL", () => {
    useLocation({
      origin: "http://[fd00::1]:8123",
      hostname: "[fd00::1]",
      pathname: "/api/hassio_ingress/private/dev/",
    });
    expect(kioskUrlForToken("kiosk-token")).toBe(
      "http://[fd00::1]:3000/k/kiosk-token",
    );
  });

  it("returns no URL without a kiosk token", () => {
    expect(kioskUrlForToken("")).toBe("");
  });
});
