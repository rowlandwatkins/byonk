// The only module that knows a URL.
//
// Every path here is RELATIVE, with no leading slash. Under Home Assistant
// Ingress the Supervisor strips a path prefix before byonk sees the request,
// so the server cannot reconstruct it and a root-absolute URL leaves the HA
// iframe. `api.test.js` pins this.

export class ConflictError extends Error {
  constructor(msg = "the file changed on disk") {
    super(msg);
    this.name = "ConflictError";
  }
}

/** 428: the If-Match header was missing, which is not a mismatch. */
export class PreconditionRequiredError extends Error {
  constructor(msg = "If-Match header required") {
    super(msg);
    this.name = "PreconditionRequiredError";
  }
}

async function fail(res) {
  const body = await res.text().catch(() => "");
  return new Error(`${res.status} ${res.statusText}${body ? `: ${body}` : ""}`);
}

async function json(url, init) {
  const res = await fetch(url, init);
  if (!res.ok) throw await fail(res);
  return res.json();
}

function qs(params) {
  const u = new URLSearchParams();
  for (const [k, v] of Object.entries(params)) {
    if (v === undefined || v === null || v === "") continue;
    u.set(k, String(v));
  }
  return u.toString();
}

export const whoami = () => json("api/whoami");

/**
 * `POST /logout` (src/api/dev_auth.rs's `logout()`) is a sibling of `/dev`,
 * not `/dev/api/...` -- `dev_auth_router()` merges it into the nest root
 * alongside `/login`, deliberately outside `require_dev`, so the relative
 * URL here is "logout", not "api/logout". The handler answers with a
 * `Set-Cookie` clearing the session and a redirect to `login`; nothing in
 * that body is needed here; only that the round trip actually happened.
 */
export async function logout() {
  const res = await fetch("logout", { method: "POST" });
  if (!res.ok) throw await fail(res);
}

export const listRepos = () => json("api/repos");
export const listScreens = () => json("api/screens");
export const listFiles = (ref) => json(`api/files?${qs({ ref })}`);

export async function readFile(ref, name) {
  const res = await fetch(`api/file?${qs({ ref, name })}`);
  if (!res.ok) throw await fail(res);
  return { text: await res.text(), etag: res.headers.get("ETag") };
}

/**
 * Write one file.
 *
 * byonk's If-Match semantics are its own, not RFC 9110's: `*` means "create,
 * and fail with 412 if it already exists", so a null etag is how a new file
 * is written. A missing header is 428 -- "you forgot it" -- which is
 * deliberately a different failure from a mismatch.
 */
export async function writeFile(ref, name, text, etag) {
  const res = await fetch(`api/file?${qs({ ref, name })}`, {
    method: "PUT",
    headers: { "If-Match": etag ?? "*", "Content-Type": "text/plain" },
    body: text,
  });
  if (res.status === 412) throw new ConflictError();
  if (res.status === 428) throw new PreconditionRequiredError();
  if (!res.ok) throw await fail(res);
  return { etag: res.headers.get("ETag") };
}

/** URL of one file's raw bytes (an `<img src>` or a download link). `v` busts the cache. */
export const rawUrl = (ref, name, v) => `api/file/raw?${qs({ ref, name, v })}`;

/** The current etag of any file (text or binary), read with HEAD. */
export async function rawEtag(ref, name) {
  const res = await fetch(rawUrl(ref, name), { method: "HEAD" });
  if (!res.ok) throw await fail(res);
  return res.headers.get("ETag");
}

/**
 * Write raw bytes (an asset). Same If-Match rules as `writeFile`: a null etag
 * is `*`, "create, 412 if it exists"; an etag replaces.
 */
export async function putRaw(ref, name, body, etag) {
  const res = await fetch(rawUrl(ref, name), {
    method: "PUT",
    headers: { "If-Match": etag ?? "*" },
    body,
  });
  if (res.status === 412) throw new ConflictError();
  if (res.status === 428) throw new PreconditionRequiredError();
  if (!res.ok) throw await fail(res);
  return { etag: res.headers.get("ETag") };
}

/** Rename one file inside its screen. 412 (`to` exists) is a ConflictError. */
export async function renameFile(ref, from, to) {
  const res = await fetch("api/file/rename", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ ref, from, to }),
  });
  if (res.status === 412) throw new ConflictError();
  if (!res.ok) throw await fail(res);
}

export async function deleteFile(ref, name) {
  const res = await fetch(`api/file?${qs({ ref, name })}`, { method: "DELETE" });
  if (!res.ok) throw await fail(res);
}

async function post(url, body) {
  const res = await fetch(url, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body),
  });
  if (!res.ok) throw await fail(res);
  // The rule, not a list of today's endpoints: a handler may answer with a
  // body or without one, so read the text and only parse when there is
  // something to parse. An earlier version enumerated the endpoints instead
  // and asserted they "all return 200 with JSON"; `savePanel`'s handler
  // returns a bare `Ok(StatusCode::OK)` with an empty body,
  // and `res.json()` rejected on every successful save. `put()` and `del()`
  // below already work this way -- all three verbs now obey one rule.
  const text = await res.text();
  return text ? JSON.parse(text) : null;
}

export const createScreen = (handle, name, starter = "minimal") =>
  post("api/screen", { handle, name, starter });
export const copyScreen = (ref, to_handle, to_name) =>
  post("api/screen/copy", { ref, to_handle, to_name });
/**
 * Rename a screen inside its repo, or move it into another writable one.
 * The server points every device on it at the new ref in the same request.
 * Answers `{ref, rewritten: [device keys]}`.
 */
export const moveScreen = (ref, to_handle, to_name) =>
  post("api/screen/move", { ref, to_handle, to_name });
export const checkFile = (ref, file, text) => post("api/screen/check", { ref, file, text });

/**
 * Validate a whole screen on disk, as opposed to `checkFile`'s single draft
 * buffer.
 *
 * Answers `{ok, issues}` where each issue carries a `location` -- usually the
 * screen-relative file it belongs to, but sometimes the screen ref itself for
 * a finding no single file owns (src/services/screen_store.rs). Spec
 * 2026-09-07-dev-mode-editor-design.md:315 runs this after every successful
 * save; :326 turns its result into one green tick per clean file.
 */
export const validateScreen = (ref) => post("api/screen/validate", { ref });

export async function deleteScreen(ref) {
  const res = await fetch(`api/screen?${qs({ ref })}`, { method: "DELETE" });
  if (!res.ok) throw await fail(res);
}

/**
 * PUT/DELETE counterparts to `post()`, in the same shape: throw `fail()`'s
 * error on a non-OK status so the caller's error handling is uniform across
 * verbs.
 *
 * The colour-tuning routes below answer with a bare `StatusCode` and no body
 * (`handle_set_panel_colors` et al., `src/api/dev.rs`), so an empty 200 body
 * must not be handed to `res.json()`, which throws on empty input. `post()`
 * reads its body the same way for the same reason.
 */
async function put(url, body) {
  const res = await fetch(url, {
    method: "PUT",
    headers: body === undefined ? undefined : { "Content-Type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  if (!res.ok) throw await fail(res);
  const text = await res.text();
  return text ? JSON.parse(text) : null;
}

async function patch(url, body) {
  const res = await fetch(url, {
    method: "PATCH",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body),
  });
  if (!res.ok) throw await fail(res);
  const text = await res.text();
  return text ? JSON.parse(text) : null;
}

async function del(url) {
  const res = await fetch(url, { method: "DELETE" });
  if (!res.ok) throw await fail(res);
  const text = await res.text();
  return text ? JSON.parse(text) : null;
}

/**
 * Colour tuning (`docs/superpowers/specs/2026-09-10-dev-ui-color-tuning-design.md`
 * §7). The tuning session is keyed by **device** (only a device can be
 * standing in front of, and polls); panel overrides and saves are keyed by
 * panel (see `pushPanelOverride` / `savePanel` below).
 */
export const startTuningSession = (device) =>
  put(`api/tuning-session/${encodeURIComponent(device)}`);
export const endTuningSession = (device) => del(`api/tuning-session/${encodeURIComponent(device)}`);

const enc = encodeURIComponent;

/**
 * Dev overrides (Plan 1 Tasks 2-3): a Push puts dirty draft values on the
 * cascade's override rung for every device on a panel, or for one device.
 * Each expires 30 minutes after its last PUT.
 */
export const listOverrides = () => json("api/overrides");
export const pushPanelOverride = (panel, values) => put(`api/overrides/panels/${enc(panel)}`, values);
export const releasePanelOverride = (panel) => del(`api/overrides/panels/${enc(panel)}`);
export const pushDeviceOverride = (device, values) => put(`api/overrides/devices/${enc(device)}`, values);
export const releaseDeviceOverride = (device) => del(`api/overrides/devices/${enc(device)}`);

/**
 * Save a whole panel: `{id?, name, match?, width?, height?, colors,
 * colors_actual?, dither?}`; an absent optional field is removed, an `id`
 * other than `panel` renames it (409 when taken). Answers `{id}`.
 */
export const savePanel = (panel, rung) => post(`api/panels/${enc(panel)}/save`, rung);
/** Delete `panels.<panel>`; 409 while a device names it. */
export const deletePanel = (panel) => del(`api/panels/${enc(panel)}`);
/**
 * Save a device: the admin PATCH body (`DeviceWrite`), behind the dev login.
 * A `key` other than `key` renames the device. Answers `{key, screen}`.
 */
export const saveDevice = (key, body) => patch(`api/devices/${enc(key)}`, body);
/** Delete `devices.<key>`; 409 for DEFAULT. */
export const deleteDevice = (key) => del(`api/devices/${enc(key)}`);
/** Which devices use which panel, as the server resolves them. */
export const panelUsage = () => json("api/panel-usage");

/** Create `panels.<id>` with `{ id, name, colors, width?, height? }`; 409 when the id is taken. */
export const createPanel = (body) => post("api/panels", body);
/** Add a device: the admin POST body (`DeviceWrite`, with `key`); 409 on a duplicate. */
export const createDevice = (body) => post("api/devices", body);
/** Devices byonk has seen that no `devices:` entry configures yet. */
export const listPendingDevices = () => json("api/pending-devices");

/**
 * Fleet (device control), docs/fleet-design.md. The dev UI's operational view
 * of the whole device fleet. All delegate to the admin handlers' `*_core`
 * logic behind the dev login, so the UI uses relative, HA-Ingress-safe URLs
 * and no admin token.
 *
 * The device list is the admin `GET /api/admin/devices` shape (`AdminDevice`),
 * so a never-seen device carries `null` telemetry and a seen one carries
 * `last_seen` / `battery_voltage` / `rssi`.
 */
/** Every device, merged with its config and telemetry. */
export const listFleetDevices = () => json("api/devices");
/** A device's deck position: `{is_deck, slide_index?, slide_count?, slide_name?}`. */
export const fleetDeckStatus = (key) =>
  json(`api/devices/${enc(key)}/deck`);
/** Navigate a device's deck: `dir` is `next|previous|beginning|end`. */
export const fleetDeckNavigate = (key, dir) =>
  post(`api/devices/${enc(key)}/deck`, { dir });
/** Raw URL of a device's current slide PNG (an `<img src>`); `v` busts the cache. */
export const fleetPreviewUrl = (key, v) =>
  `api/devices/${enc(key)}/preview${v ? `?v=${v}` : ""}`;
/**
 * Force a fresh render of a device's screen server-side (Fleet Phase 2).
 * `force: true` re-runs the render and refreshes the server's preview cache,
 * so a transient data blip is corrected without waiting for the device's own
 * poll. The endpoint returns a PNG image (not JSON) — the point is the side
 * effect of re-rendering, so the response body is discarded.
 */
export const fleetPreview = async (key, { force = false } = {}) => {
  const res = await fetch(`api/devices/${enc(key)}/preview${force ? "?force" : ""}`);
  if (!res.ok) throw await fail(res);
  // Consume the body so the connection can be reused, then discard it.
  await res.arrayBuffer();
};
/** A device's recovery session state. */
export const fleetRecoverStatus = (key) => json(`api/devices/${enc(key)}/recover`);
/** Start a recovery (panel wipe) session; `wipes` optional. */
export const fleetRecoverStart = (key, wipes) =>
  post(`api/devices/${enc(key)}/recover`, { wipes });
/** Cancel a recovery session (idempotent). */
export async function fleetRecoverCancel(key) {
  const res = await fetch(`api/devices/${enc(key)}/recover`, { method: "DELETE" });
  if (!res.ok) throw await fail(res);
  const text = await res.text();
  return text ? JSON.parse(text) : null;
}

/** Trigger a PA announcement for a device. `message` is the text to display,
 *  `duration` is the number of seconds (1–300). */
export const paAnnounce = (key, message, duration = 60) =>
  post(`api/devices/${enc(key)}/pa`, { message, duration });
/** Clear a device's PA announcement (idempotent). */
export const paClear = (key) => del(`api/devices/${enc(key)}/pa`);

/** Broadcast a PA announcement to every device the Fleet list reports.
 *  `message` is the text, `duration` the seconds (1–300). Returns the number
 *  of devices reached and their keys. */
export const paBroadcast = (message, duration = 60) =>
  post(`api/pa/broadcast`, { message, duration });
/** Clear every PA announcement at once (the fleet-wide clear). */
export const paBroadcastClear = () => del(`api/pa/broadcast`);

/**
 * Screen repos (U10). The list answers `{addon_mode, repos: [Repo]}`; a
 * Repo never carries its token, only `has_token`. Add and Update start a
 * fetch in the background, so poll the list for `status`.
 */
export const listScreenRepos = () => json("api/screen-repos");
/** Add `{handle, repo, pin?, token?}`; 400 on a bad handle or a URL without a scheme, 409 when taken. */
export const addScreenRepo = (body) => post("api/screen-repos", body);
/** `{repo?, pin?, token?}`: an absent field keeps its value, "" removes a pin or token. No rename. */
export const patchScreenRepo = (handle, body) => patch(`api/screen-repos/${enc(handle)}`, body);
/** 409 while a device shows one of its screens (the message names the devices). */
export const deleteScreenRepo = (handle) => del(`api/screen-repos/${enc(handle)}`);
/** Fetch the repo again now. */
export const updateScreenRepo = (handle) => post(`api/screen-repos/${enc(handle)}/update`, {});

/**
 * POST a preview render (see docs/src/guide/dev-mode.md, "Rendering a
 * preview"). Relative, for HA Ingress. Returns the raw `Response`, so the
 * caller reads the PNG blob and the `X-Byonk-Resolution` header.
 */
export const renderPreview = (body) =>
  fetch("api/render", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body),
  });
export const eventsUrl = () => "api/events";
