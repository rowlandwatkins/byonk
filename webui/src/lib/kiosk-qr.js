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
 * Build the kiosk URL for a device's token, relative to the current origin.
 * The Fleet pane is same-origin with the byonk server, so `location.origin`
 * gives the correct `http://host:port`. On a TV/iPad the URL is the one
 * encoded in the QR; the origin is the LAN address byonk is reachable at.
 *
 * @param {string} token - the device's kiosk token
 * @returns {string} the full kiosk URL
 */
export function kioskUrlForToken(token) {
  if (!token) return "";
  const origin =
    typeof location !== "undefined" ? location.origin : "http://byonk";
  return `${origin}/k/${encodeURIComponent(token)}`;
}
