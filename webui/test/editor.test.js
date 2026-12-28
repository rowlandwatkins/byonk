import { describe, it, expect, vi, beforeEach } from "vitest";
import { editor, rewriteSlidesBlock, readSlidesBlock } from "../src/lib/state/editor.svelte.js";
import { screens } from "../src/lib/state/screens.svelte.js";
import * as api from "../src/lib/api.js";

beforeEach(() => {
  vi.restoreAllMocks();
  editor.reset();
  editor.files = [];
  screens.error = null;
  screens.list = [];
});

describe("editor store", () => {
  it("keeps dirty and error as separate signals", async () => {
    // Spec §7: they look alike in the UI and mean different things. A buffer
    // can be dirty and valid, or clean and broken.
    vi.spyOn(api, "readFile").mockResolvedValue({ text: "ok", etag: '"1"' });
    await editor.open("local/a", "script.lua");

    expect(editor.active.dirty).toBe(false);
    editor.setText("bad");
    expect(editor.active.dirty).toBe(true);
    expect(editor.active.issues).toEqual([]);

    vi.spyOn(api, "checkFile").mockResolvedValue({
      ok: false,
      issues: [{ severity: "error", location: "script.lua", message: "boom", line: 1 }],
    });
    await editor.check();
    expect(editor.active.issues).toHaveLength(1);
    expect(editor.active.dirty).toBe(true);

    vi.spyOn(api, "writeFile").mockResolvedValue({ etag: '"2"' });
    await editor.save();
    expect(editor.active.dirty).toBe(false);
    expect(editor.active.issues).toHaveLength(1); // still broken, just saved
  });

  // Ruling 64, fix-round guard: the old hand-written UI's `scheduleCheck`
  // (static/dev/dev.js, pre-rewrite) fired the check request and wrote its
  // response straight into the editor with no staleness check at all. An
  // async round trip started for an older buffer can resolve AFTER the
  // user has typed further -- writing that stale response over the
  // meanwhile-updated `issues` would show diagnostics for text the buffer
  // no longer contains. `check()` must compare the buffer's CURRENT text
  // against what it actually sent before applying a response.
  it("discards a check() response if the buffer changed while the request was in flight", async () => {
    vi.spyOn(api, "readFile").mockResolvedValue({ text: "a", etag: '"1"' });
    await editor.open("local/a", "script.lua");

    let resolveCheck;
    vi.spyOn(api, "checkFile").mockImplementation(
      () => new Promise((resolve) => (resolveCheck = resolve)),
    );

    const pending = editor.check(); // in flight, checking text "a"
    editor.setText("b"); // the buffer moves on before the response arrives

    resolveCheck({
      ok: false,
      issues: [{ severity: "error", location: "script.lua", message: "boom", line: 1 }],
    });
    await pending;

    // The stale response (for "a") must not land now that the buffer reads
    // "b" -- applying it would show a diagnostic for text that is no longer
    // in the editor.
    expect(editor.active.issues).toEqual([]);
  });

  it("handles the tab lifecycle, including closing the active one", async () => {
    vi.spyOn(api, "readFile").mockResolvedValue({ text: "x", etag: '"1"' });
    await editor.open("local/a", "one.lua");
    await editor.open("local/a", "two.lua");
    await editor.open("local/a", "three.lua");
    expect(editor.tabs).toHaveLength(3);

    editor.activeIndex = 1;
    editor.close(1);
    expect(editor.tabs.map((t) => t.name)).toEqual(["one.lua", "three.lua"]);
    // Closing the active tab must land on a real neighbour, not off the end.
    expect(editor.activeIndex).toBeLessThan(editor.tabs.length);
    expect(editor.active).not.toBeNull();

    editor.close(0);
    editor.close(0);
    expect(editor.tabs).toHaveLength(0);
    expect(editor.active).toBeNull();
  });

  it("opens an already-open file by focusing its tab, not duplicating it", async () => {
    vi.spyOn(api, "readFile").mockResolvedValue({ text: "x", etag: '"1"' });
    await editor.open("local/a", "one.lua");
    await editor.open("local/a", "one.lua");
    expect(editor.tabs).toHaveLength(1);
  });

  it("marks a tab read-only when its repo is not writable", async () => {
    vi.spyOn(api, "readFile").mockResolvedValue({ text: "x", etag: '"1"' });
    await editor.open("byonk-builtin/b", "script.lua", { readOnly: true });
    expect(editor.active.readOnly).toBe(true);
  });

  it("sends the etag on save and surfaces a conflict", async () => {
    vi.spyOn(api, "readFile").mockResolvedValue({ text: "x", etag: '"1"' });
    await editor.open("local/a", "script.lua");
    editor.setText("y");

    const write = vi.spyOn(api, "writeFile").mockRejectedValue(new api.ConflictError());
    await expect(editor.save()).rejects.toBeInstanceOf(api.ConflictError);
    expect(write.mock.calls[0][3]).toBe('"1"');
    expect(editor.active.dirty).toBe(true); // a failed save does not clean it
  });

  it("replaceFromDisk swaps the buffer and clears dirty", async () => {
    vi.spyOn(api, "readFile").mockResolvedValue({ text: "x", etag: '"1"' });
    await editor.open("local/a", "script.lua");
    editor.setText("mine");
    expect(editor.active.dirty).toBe(true);

    vi.spyOn(api, "readFile").mockResolvedValue({ text: "theirs", etag: '"2"' });
    await editor.replaceFromDisk("local/a", "script.lua");
    expect(editor.active.text).toBe("theirs");
    expect(editor.active.etag).toBe('"2"');
    expect(editor.active.dirty).toBe(false);
  });
});

// --- Task 1: loadScreen() ---------------------------------------------
//
// Before this fix, nothing ever called `api.listFiles()`, so selecting a
// screen never populated `editor.files` and the tab strip had nothing to
// render.
describe("editor.loadScreen()", () => {
  it("populates files from api.listFiles", async () => {
    const entries = [
      { name: "meta.yaml", size: 1, text: true },
      { name: "script.lua", size: 2, text: true },
      { name: "screen.svg", size: 3, text: true },
    ];
    vi.spyOn(api, "listFiles").mockResolvedValue(entries);
    vi.spyOn(api, "readFile").mockResolvedValue({ text: "-- lua", etag: '"1"' });

    await editor.loadScreen("local/a");

    expect(editor.files).toEqual(entries);
  });

  it("auto-opens script.lua when present and text", async () => {
    vi.spyOn(api, "listFiles").mockResolvedValue([
      { name: "script.lua", size: 2, text: true },
    ]);
    vi.spyOn(api, "readFile").mockResolvedValue({ text: "-- lua", etag: '"1"' });

    await editor.loadScreen("local/a");

    expect(editor.active?.name).toBe("script.lua");
    expect(editor.active?.text).toBe("-- lua");
  });

  it("does not auto-open when script.lua is absent", async () => {
    vi.spyOn(api, "listFiles").mockResolvedValue([{ name: "meta.yaml", size: 1, text: true }]);
    const readFileSpy = vi.spyOn(api, "readFile");

    await editor.loadScreen("local/a");

    expect(editor.tabs).toHaveLength(0);
    expect(readFileSpy).not.toHaveBeenCalled();
  });

  it("does not auto-open a script.lua entry that is text: false", async () => {
    vi.spyOn(api, "listFiles").mockResolvedValue([
      { name: "script.lua", size: 2, text: false },
    ]);
    const readFileSpy = vi.spyOn(api, "readFile");

    await editor.loadScreen("local/a");

    expect(editor.tabs).toHaveLength(0);
    expect(readFileSpy).not.toHaveBeenCalled();
  });

  it("loadScreen(null) empties files", async () => {
    vi.spyOn(api, "listFiles").mockResolvedValue([{ name: "meta.yaml", size: 1, text: true }]);
    await editor.loadScreen("local/a");
    expect(editor.files).toHaveLength(1);

    await editor.loadScreen(null);
    expect(editor.files).toEqual([]);
  });

  it("switching screens clears the previous screen's buffers", async () => {
    vi.spyOn(api, "listFiles").mockResolvedValue([{ name: "one.lua", size: 1, text: true }]);
    vi.spyOn(api, "readFile").mockResolvedValue({ text: "x", etag: '"1"' });
    await editor.open("local/a", "one.lua");
    expect(editor.tabs).toHaveLength(1);

    vi.spyOn(api, "listFiles").mockResolvedValue([{ name: "two.lua", size: 1, text: true }]);
    await editor.loadScreen("local/b");

    expect(editor.tabs).toHaveLength(0);
    expect(editor.active).toBeNull();
  });

  it("a rejecting listFiles sets screens.error, leaves files empty, and does not reject", async () => {
    vi.spyOn(api, "listFiles").mockRejectedValue(new Error("disk gone"));

    await expect(editor.loadScreen("local/a")).resolves.toBeUndefined();

    expect(editor.files).toEqual([]);
    expect(screens.error).toEqual({ op: "files", message: "disk gone" });
    // Not editor.error -- StatusStrip hard-codes a "save:" prefix on that
    // field (Ruling R6), which would misreport a listing failure as one.
    expect(editor.error).toBeNull();
  });

  // Fix round 1, Important finding: loadScreen() set screens.error on a
  // failure but never cleared it on a later success -- giving up on a
  // broken screen and picking a working one (or just deselecting) left the
  // stale banner on screen forever. FilesPane.run() establishes the house
  // convention (a fresh operation clears the previous failure first);
  // loadScreen() now follows it, same as any other user-initiated
  // operation -- unlike screens.load()'s boot-time load, which has no
  // previous failure of its own to drop.
  it("a successful load after a failed one clears the stale screens.error", async () => {
    vi.spyOn(api, "listFiles").mockRejectedValueOnce(new Error("disk gone"));
    await editor.loadScreen("local/a");
    expect(screens.error).toEqual({ op: "files", message: "disk gone" });

    vi.spyOn(api, "listFiles").mockResolvedValue([{ name: "meta.yaml", size: 1, text: true }]);
    await editor.loadScreen("local/b");

    expect(screens.error).toBeNull();
    expect(editor.files).toEqual([{ name: "meta.yaml", size: 1, text: true }]);
  });
});

describe("createEditor read-only mechanism (Ruling 24)", () => {
  // Deferred to Task 14 (browser verification is the controller's job on
  // this branch): a real keystroke through CodeMirror's key handling is not
  // exercised here. This checks the two mechanisms spec §8.6 needs instead:
  // `EditorState.readOnly` alone still allows a caret and some commands, so
  // `EditorView.editable` (which controls the DOM's contenteditable
  // attribute) must ALSO be false.
  //
  // Deviation from the ruling's literal assertion: `view.contentDOM
  // .contentEditable` (the `contentEditable` IDL property) is `undefined`
  // under jsdom 30 -- jsdom does not implement that accessor, confirmed by
  // probing it directly: `getAttribute("contenteditable")` returned the
  // string `"false"` while `.contentEditable` and `.isContentEditable` were
  // both absent from the result entirely (`JSON.stringify` drops
  // `undefined`). `EditorView.editable` is reflected onto the DOM as the
  // `contenteditable` content attribute, so asserting on `getAttribute`
  // checks the same mechanism a real browser's IDL property would expose.
  it("sets both state.readOnly and the contenteditable attribute to false", async () => {
    const { createEditor } = await import("../src/lib/codemirror.js");
    const host = document.createElement("div");
    const { view, destroy } = createEditor(host, { doc: "abc", readOnly: true });
    try {
      expect(view.state.readOnly).toBe(true);
      expect(view.contentDOM.getAttribute("contenteditable")).toBe("false");
    } finally {
      destroy();
    }
  });

  it("a writable editor has state.readOnly=false and contenteditable=true", async () => {
    const { createEditor } = await import("../src/lib/codemirror.js");
    const host = document.createElement("div");
    const { view, destroy } = createEditor(host, { doc: "abc", readOnly: false });
    try {
      expect(view.state.readOnly).toBe(false);
      expect(view.contentDOM.getAttribute("contenteditable")).toBe("true");
    } finally {
      destroy();
    }
  });
});

// StatusBar (Task 10, spec §1) needs the cursor's line/column. `opts.onCursor`
// is the only way out of CodeMirror's own EditorView -- this proves it fires
// with the real 1-based line/col on both a selection move and a doc change,
// against the REAL module (not EditorPane's mock in editorpane.test.js,
// which only proves wiring, not that codemirror.js actually reports the
// right numbers).
describe("createEditor onCursor", () => {
  it("reports 1-based line/col on a caret move and on a doc change", async () => {
    const { createEditor } = await import("../src/lib/codemirror.js");
    const host = document.createElement("div");
    const calls = [];
    const { view, destroy } = createEditor(host, {
      doc: "one\ntwo\nthree",
      onCursor: (line, col) => calls.push([line, col]),
    });
    try {
      const line2From = view.state.doc.line(2).from;

      calls.length = 0;
      view.dispatch({ selection: { anchor: line2From } });
      expect(calls.at(-1)).toEqual([2, 1]);

      view.dispatch({ selection: { anchor: line2From + 2 } });
      expect(calls.at(-1)).toEqual([2, 3]);

      // A doc change moves the caret too (setDoc's full-document replace,
      // used on a tab swap, is exactly this): the tab-swap case must not
      // require a second, separate call to report the new position. A
      // full-document replace maps the old selection (inside the replaced
      // range) to the start of the new content, not its end -- confirmed
      // directly against CodeMirror's own mapping, not assumed.
      calls.length = 0;
      view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: "x" } });
      expect(calls).toHaveLength(1);
      expect(calls[0]).toEqual([1, 1]);
    } finally {
      destroy();
    }
  });

  it("does not require onCursor -- it stays optional like onChange", async () => {
    const { createEditor } = await import("../src/lib/codemirror.js");
    const host = document.createElement("div");
    const { view, destroy } = createEditor(host, { doc: "abc" });
    try {
      expect(() => view.dispatch({ selection: { anchor: 1 } })).not.toThrow();
    } finally {
      destroy();
    }
  });
});

// Ruling 64: `editor.svelte.js`'s `check()` and `codemirror.js`'s
// `setDiagnostics()` were each individually fine -- the defect was that
// NOTHING called them together. This proves the two real modules (not
// EditorPane's mock, see editorpane.test.js for the wiring-level proof)
// actually connect: a syntax error reported by `check()` must show up as a
// real CodeMirror diagnostic, not just as an entry in `editor.active.issues`.
describe("editor.check() + real CodeMirror (Ruling 64)", () => {
  it("a checked syntax error becomes a real CodeMirror diagnostic", async () => {
    const { createEditor } = await import("../src/lib/codemirror.js");
    const { diagnosticCount } = await import("@codemirror/lint");

    vi.spyOn(api, "readFile").mockResolvedValue({ text: "bad lua", etag: '"1"' });
    await editor.open("local/a", "script.lua");

    const host = document.createElement("div");
    const cm = createEditor(host, { doc: editor.active.text, language: "lua" });
    try {
      expect(diagnosticCount(cm.view.state)).toBe(0);

      vi.spyOn(api, "checkFile").mockResolvedValue({
        ok: false,
        issues: [{ severity: "error", location: "script.lua", message: "boom", line: 1 }],
      });
      await editor.check();
      cm.setDiagnostics(editor.active.issues); // EditorPane's own $effect does exactly this

      expect(diagnosticCount(cm.view.state)).toBe(1);
    } finally {
      cm.destroy();
    }
  });
});

// --- Deck slide management (U-deck) ------------------------------------
//
// A deck's slides live in two places: `meta.yaml`'s `slides:` list (order +
// names) and one `slides/{name}.svg` per slide. The slide ops keep both in
// lockstep. These tests cover the pure block rewriter (no I/O) and the
// store's ops (mocked api + a screens.list entry that marks the screen a
// deck).

describe("rewriteSlidesBlock / readSlidesBlock", () => {
  it("rewrites an existing slides: block, preserving other keys", () => {
    const meta = "title: My Deck\nbyonk: \"0.21\"\nrefresh: 300\nslides:\n  - a\n  - b\n";
    const out = rewriteSlidesBlock(meta, ["b", "c", "d"]);
    expect(readSlidesBlock(out)).toEqual(["b", "c", "d"]);
    // The other keys survive, untouched.
    expect(out).toContain("title: My Deck");
    expect(out).toContain("byonk: \"0.21\"");
    expect(out).toContain("refresh: 300");
    // And the old slide names are gone.
    expect(out).not.toMatch(/^\s+-\s+a\s*$/m);
  });

  it("appends a slides: block when none exists", () => {
    const meta = "title: My Deck\nrefresh: 300\n";
    const out = rewriteSlidesBlock(meta, ["x", "y"]);
    expect(readSlidesBlock(out)).toEqual(["x", "y"]);
    expect(out).toContain("title: My Deck");
  });

  it("writes an explicit empty list for an empty deck", () => {
    const out = rewriteSlidesBlock("title: D\n", []);
    expect(readSlidesBlock(out)).toEqual([]);
    expect(out).toMatch(/slides: \[\]/);
  });

  it("reads an inline slides: [] and slides: [a, b] form", () => {
    expect(readSlidesBlock("slides: []\n")).toEqual([]);
    expect(readSlidesBlock("slides: [a, b]\n")).toEqual(["a", "b"]);
  });

  it("replaces an inline list instead of adding a second slides: key", () => {
    for (const inline of ["slides: []", "slides: [a, b]", "slides: [a, b] # order"]) {
      const out = rewriteSlidesBlock(`title: D\n${inline}\nrefresh: 300\n`, ["b", "c"]);
      expect(out).toBe("title: D\nslides:\n  - b\n  - c\nrefresh: 300");
    }
  });

  it("quotes names YAML would not read as strings", () => {
    const out = rewriteSlidesBlock("title: D\n", ["ok name", "Q4: x", "2026", "yes", "a #b"]);
    expect(out).toContain('  - ok name\n  - "Q4: x"\n  - "2026"\n  - "yes"\n  - "a #b"');
  });

  it("is a no-op on a meta with no slides: and returns the list unchanged", () => {
    const meta = "title: Static\nscreen.svg\n";
    expect(readSlidesBlock(meta)).toEqual([]);
  });

  it("round-trips a real deck starter meta", () => {
    const starter = [
      "title: Deck",
      'byonk: "0.21"',
      "refresh: 300",
      "type: deck",
      "slides:",
      "  - title",
      "  - content",
      "",
    ].join("\n");
    expect(readSlidesBlock(starter)).toEqual(["title", "content"]);
    const reordered = rewriteSlidesBlock(starter, ["content", "title"]);
    expect(readSlidesBlock(reordered)).toEqual(["content", "title"]);
    expect(reordered).toContain("type: deck");
  });
});

describe("editor.deckSlides", () => {
  it("is empty when no screen is loaded", () => {
    expect(editor.deckSlides).toEqual([]);
  });

  it("is empty for a static screen even if it had a stale slides field", () => {
    editor.ref = "local/a";
    screens.list = [{ ref: "local/a", type: "static", slides: [] }];
    expect(editor.deckSlides).toEqual([]);
  });

  it("returns the slides for a deck screen, in meta.yaml order", () => {
    editor.ref = "local/deck";
    screens.list = [{ ref: "local/deck", type: "deck", slides: ["a", "b", "c"] }];
    expect(editor.deckSlides).toEqual(["a", "b", "c"]);
  });
});

describe("editor slide ops (add / remove / reorder / rename)", () => {
  function loadDeck(ref, slides) {
    editor.ref = ref;
    screens.list = [{ ref, type: "deck", slides }];
    editor.files = [
      { name: "meta.yaml", size: 1, text: true },
      ...slides.map((s) => ({ name: `slides/${s}.svg`, size: 1, text: true })),
    ];
    // meta.yaml reads back with its slides block.
    vi.spyOn(api, "readFile").mockImplementation((_r, name) => {
      if (name === "meta.yaml") {
        return Promise.resolve({
          text: `title: D\ntype: deck\nslides:\n${slides.map((s) => `  - ${s}`).join("\n")}\n`,
          etag: '"1"',
        });
      }
      return Promise.resolve({ text: "svg", etag: '"1"' });
    });
  }

  it("addSlide scaffolds the SVG and appends the name to meta.yaml", async () => {
    loadDeck("local/deck", ["a", "b"]);
    const write = vi.spyOn(api, "writeFile").mockResolvedValue({ etag: '"2"' });
    vi.spyOn(api, "listFiles").mockResolvedValue(editor.files);
    vi.spyOn(screens, "refresh").mockResolvedValue(undefined);

    const name = await editor.addSlide("c");
    expect(name).toBe("c");
    // The SVG was scaffolded first (create-only, null etag).
    expect(write.mock.calls[0][1]).toBe("slides/c.svg");
    expect(write.mock.calls[0][3]).toBeNull();
    // Then meta.yaml was rewritten with the new list.
    const metaWrite = write.mock.calls.find((c) => c[1] === "meta.yaml");
    expect(metaWrite).toBeTruthy();
    expect(readSlidesBlock(metaWrite[2])).toEqual(["a", "b", "c"]);
  });

  it("addSlide rolls the scaffolded SVG back if the meta write fails", async () => {
    loadDeck("local/deck", ["a"]);
    vi.spyOn(api, "writeFile").mockResolvedValue({ etag: '"2"' });
    // Make the meta.yaml write fail (the SVG write succeeds first).
    vi.spyOn(api, "writeFile")
      .mockImplementation((r, name) =>
        name === "meta.yaml" ? Promise.reject(new Error("meta write failed")) : Promise.resolve({ etag: '"2"' }));
    const del = vi.spyOn(api, "deleteFile").mockResolvedValue(undefined);
    vi.spyOn(screens, "refresh").mockResolvedValue(undefined);

    const name = await editor.addSlide("b");
    expect(name).toBeNull();
    // The orphaned SVG was rolled back.
    expect(del).toHaveBeenCalledWith("local/deck", "slides/b.svg");
  });

  it("removeSlide deletes the SVG and drops the name from meta.yaml", async () => {
    loadDeck("local/deck", ["a", "b", "c"]);
    const write = vi.spyOn(api, "writeFile").mockResolvedValue({ etag: '"2"' });
    const del = vi.spyOn(api, "deleteFile").mockResolvedValue(undefined);
    vi.spyOn(api, "listFiles").mockResolvedValue(editor.files);
    vi.spyOn(screens, "refresh").mockResolvedValue(undefined);

    const ok = await editor.removeSlide("b");
    expect(ok).toBe(true);
    expect(del).toHaveBeenCalledWith("local/deck", "slides/b.svg");
    const metaWrite = write.mock.calls.find((c) => c[1] === "meta.yaml");
    expect(readSlidesBlock(metaWrite[2])).toEqual(["a", "c"]);
  });

  it("removeSlide tolerates a missing SVG (the deck was already broken)", async () => {
    loadDeck("local/deck", ["a", "ghost"]);
    const write = vi.spyOn(api, "writeFile").mockResolvedValue({ etag: '"2"' });
    vi.spyOn(api, "deleteFile").mockRejectedValue(new Error("no such file"));
    vi.spyOn(api, "listFiles").mockResolvedValue(editor.files);
    vi.spyOn(screens, "refresh").mockResolvedValue(undefined);

    const ok = await editor.removeSlide("ghost");
    expect(ok).toBe(true); // a missing SVG must not block removing it from the list
    const metaWrite = write.mock.calls.find((c) => c[1] === "meta.yaml");
    expect(readSlidesBlock(metaWrite[2])).toEqual(["a"]);
  });

  it("reorderSlides rewrites meta.yaml's order, leaving the SVGs untouched", async () => {
    loadDeck("local/deck", ["a", "b", "c"]);
    const write = vi.spyOn(api, "writeFile").mockResolvedValue({ etag: '"2"' });
    vi.spyOn(api, "listFiles").mockResolvedValue(editor.files);
    vi.spyOn(screens, "refresh").mockResolvedValue(undefined);

    const ok = await editor.reorderSlides(["c", "a", "b"]);
    expect(ok).toBe(true);
    const metaWrite = write.mock.calls.find((c) => c[1] === "meta.yaml");
    expect(readSlidesBlock(metaWrite[2])).toEqual(["c", "a", "b"]);
  });

  it("reorderSlides refuses a list that is not a permutation of the current one", async () => {
    loadDeck("local/deck", ["a", "b"]);
    const write = vi.spyOn(api, "writeFile").mockResolvedValue({ etag: '"2"' });

    expect(await editor.reorderSlides(["a"])).toBe(false); // dropped b
    expect(await editor.reorderSlides(["a", "zzz"])).toBe(false); // invented zzz
    expect(write).not.toHaveBeenCalled();
  });

  it("renameSlide rewrites meta.yaml and renames the SVG", async () => {
    loadDeck("local/deck", ["a", "b"]);
    const write = vi.spyOn(api, "writeFile").mockResolvedValue({ etag: '"2"' });
    const rename = vi.spyOn(api, "renameFile").mockResolvedValue(undefined);
    vi.spyOn(api, "listFiles").mockResolvedValue(editor.files);
    vi.spyOn(screens, "refresh").mockResolvedValue(undefined);

    const ok = await editor.renameSlide("a", "alpha");
    expect(ok).toBe(true);
    expect(rename).toHaveBeenCalledWith("local/deck", "slides/a.svg", "slides/alpha.svg");
    const metaWrite = write.mock.calls.find((c) => c[1] === "meta.yaml");
    expect(readSlidesBlock(metaWrite[2])).toEqual(["alpha", "b"]);
  });

  it("renameSlide refuses a name that already exists", async () => {
    loadDeck("local/deck", ["a", "b"]);
    const write = vi.spyOn(api, "writeFile").mockResolvedValue({ etag: '"2"' });

    const ok = await editor.renameSlide("a", "b");
    expect(ok).toBe(false);
    expect(editor.error?.op).toBe("slide");
    expect(write).not.toHaveBeenCalled();
  });

  it("refuses a listed or unsafe name before writing anything", async () => {
    loadDeck("local/deck", ["a", "b"]);
    const write = vi.spyOn(api, "writeFile").mockResolvedValue({ etag: '"2"' });

    for (const bad of ["b", "Q&A", "Q4: revenue", "{{ x }}", "../x"]) {
      editor.error = null;
      expect(await editor.addSlide(bad)).toBeNull();
      expect(editor.error?.op).toBe("slide");
      editor.error = null;
      expect(await editor.renameSlide("a", bad)).toBe(false);
      expect(editor.error?.op).toBe("slide");
    }
    expect(write).not.toHaveBeenCalled();
  });

  it("keeps the reason when a failed rename is rolled back", async () => {
    loadDeck("local/deck", ["a", "b"]);
    const write = vi.spyOn(api, "writeFile").mockResolvedValue({ etag: '"2"' });
    vi.spyOn(api, "renameFile").mockRejectedValue(new Error("disk full"));
    vi.spyOn(api, "listFiles").mockResolvedValue(editor.files);
    vi.spyOn(screens, "refresh").mockResolvedValue(undefined);

    expect(await editor.renameSlide("a", "alpha")).toBe(false);
    expect(editor.error?.message).toBe("disk full");
    expect(readSlidesBlock(write.mock.calls.at(-1)[2])).toEqual(["a", "b"]);
  });

  it("keeps the reason when a failed add is rolled back", async () => {
    loadDeck("local/deck", ["a"]);
    vi.spyOn(api, "writeFile").mockImplementation((_r, name) =>
      name === "meta.yaml" ? Promise.reject(new Error("meta write failed")) : Promise.resolve({ etag: '"2"' }));
    vi.spyOn(api, "deleteFile").mockResolvedValue(undefined);
    vi.spyOn(api, "listFiles").mockResolvedValue(editor.files);

    expect(await editor.addSlide("b")).toBeNull();
    expect(editor.error?.message).toBe("meta write failed");
  });

  it("runs one slide op at a time, and frees up after a failure", async () => {
    loadDeck("local/deck", ["a", "b"]);
    vi.spyOn(api, "writeFile").mockRejectedValue(new Error("nope"));
    const rename = vi.spyOn(api, "renameFile").mockResolvedValue(undefined);

    const first = editor.renameSlide("a", "alpha");
    expect(editor.slideBusy).toBe(true);
    expect(await editor.renameSlide("a", "alpha")).toBe(false);
    expect(await editor.reorderSlides(["b", "a"])).toBe(false);
    expect(await first).toBe(false);
    expect(api.writeFile).toHaveBeenCalledTimes(1);
    expect(rename).not.toHaveBeenCalled();
    expect(editor.slideBusy).toBe(false);
  });

  it("finishes on the screen it began on when another is selected meanwhile", async () => {
    loadDeck("local/deck", ["title"]);
    const other = [{ name: "slides/title.svg", size: 9, text: true }];
    vi.spyOn(api, "writeFile").mockImplementation(async () => {
      editor.ref = "local/other";
      editor.files = other;
      return { etag: '"2"' };
    });
    const rename = vi.spyOn(api, "renameFile").mockResolvedValue(undefined);
    vi.spyOn(api, "listFiles").mockResolvedValue([{ name: "slides/intro.svg", size: 1, text: true }]);
    vi.spyOn(screens, "refresh").mockResolvedValue(undefined);

    expect(await editor.renameSlide("title", "intro")).toBe(true);
    expect(rename).toHaveBeenCalledWith("local/deck", "slides/title.svg", "slides/intro.svg");
    // The other screen's listing is not replaced by the deck's.
    expect(editor.files).toEqual(other);
  });
});
