// Kiosk QR: a virtual device's public URL (`/k/{token}`) rendered as a QR code
// the operator scans with an iPad/TV camera. The token is the URL's last path
// segment, so the URL is fully self-contained — the page it opens needs no
// login, no cookie. The QR is generated client-side with `qrcode` (no server
// round-trip, no new endpoint).
//
// `qrcode.toDataURL` is async; this returns a promise the component awaits in
// `onMount`/`$effect`. A data-URL keeps the card dependency-free (an `<img>`
// `src`), and it is cheap to regenerate when the token changes.

import QRCode from "qrcode";

/**
 * Render a kiosk URL as a `data:image/png;base64,...` data URL.
 *
 * @param {string} url - the full kiosk URL (`http://host/k/{token}`)
 * @returns {Promise<string>} a PNG data URL
 */
export function kioskQrDataUrl(url) {
  return QRCode.toDataURL(url, {
    margin: 1,
    width: 128,
    errorCorrectionLevel: "M",
  });
}

/**
 * Build the kiosk URL for a device's token.
 *
 * Outside Home Assistant the Fleet pane is same-origin with Byonk, so the
 * current origin is correct. Under HA ingress, however, that origin is the HA
 * frontend and its path contains a privileged ingress credential. The kiosk
 * must instead use the add-on's published, plain-HTTP LAN port (3000 in
 * `homeassistant/byonk/config.yaml`): this keeps the QR self-contained with
 * only the kiosk token and avoids sending a TV/iPad through HA login or
 * disclosing the ingress credential. Keep the port in sync with that manifest.
 *
 * @param {string} token - the device's kiosk token
 * @returns {string} the full kiosk URL
 */
export function kioskUrlForToken(token) {
  if (!token) return "";
  const current = typeof location !== "undefined" ? location : null;
  const origin = current?.origin ?? "http://byonk";
  const encodedToken = encodeURIComponent(token);
  if (current?.pathname?.includes("/api/hassio_ingress/")) {
    let hostname = current.hostname || new URL(origin).hostname;
    if (hostname.includes(":") && !hostname.startsWith("[")) {
      hostname = `[${hostname}]`;
    }
    return `http://${hostname}:3000/k/${encodedToken}`;
  }
  return `${origin}/k/${encodedToken}`;
}
