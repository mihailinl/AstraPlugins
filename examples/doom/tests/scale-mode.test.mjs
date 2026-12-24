// ui/doom.js against a page of stand-ins: where the canvas is put for each Scale Mode.
// Run: node --test examples/doom/tests/*.test.mjs
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import vm from "node:vm";

const SOURCE = readFileSync(new URL("../ui/doom.js", import.meta.url), "utf8");

function element() {
  const style = {};
  const children = [];
  return {
    children,
    dataset: {},
    style: { setProperty: (k, v) => (style[k] = v) },
    css: style,
    appendChild(child) {
      children.push(child);
    },
    addEventListener() {},
    removeEventListener() {},
    getAttribute: () => null,
    focus() {},
    querySelector: () => null,
  };
}

/** Opens the page in a 1100x700 window; `page` is the room the plugin was given. */
async function open({ mode, page = [800, 700], dpr = 1 }) {
  const canvas = element();
  const wrap = Object.assign(element(), {
    clientWidth: page[0],
    clientHeight: page[1],
    querySelector: () => canvas,
  });
  const root = Object.assign(element(), {
    querySelector: (s) => (s === ".doom-wrap" ? wrap : element()),
  });
  const calls = [];
  let pictureChanged, pageResized;
  const window = {
    innerWidth: 1100,
    innerHeight: 700,
    devicePixelRatio: dpr,
    __astraPluginBridge: {
      doom: {
        callBackend: async (method) => {
          calls.push(method);
          return { scale_mode: mode };
        },
      },
    },
  };
  // As Astra's bridge makes it: the object may be filled, never replaced.
  Object.defineProperty(window, "__astraPluginCleanup", { value: {}, writable: false });
  const keys = [];
  const document = {
    currentScript: { parentElement: root },
    head: element(),
    body: element(),
    createElement: element,
    getElementById: () => null,
    querySelectorAll: () => [],
    addEventListener: (name) => keys.push(name),
    removeEventListener: (name) => keys.splice(keys.indexOf(name), 1),
  };
  class MutationObserver {
    constructor(f) {
      pictureChanged = f;
    }
    observe() {}
    disconnect() {}
  }
  class ResizeObserver extends MutationObserver {
    constructor(f) {
      const picture = pictureChanged;
      super(f);
      pageResized = f;
      pictureChanged = picture;
    }
  }
  vm.runInNewContext(SOURCE, {
    window,
    document,
    MutationObserver,
    ResizeObserver,
    Element: { prototype: {} },
    console,
    setTimeout: () => 0,
  });
  await new Promise((resolve) => setImmediate(resolve));
  const size = () => [canvas.css.width, canvas.css.height].map((v) => Math.round(parseFloat(v)));
  return {
    calls,
    size,
    window,
    keys,
    /** The engine starts and gives the canvas the size it read from the page. */
    start() {
      [canvas.width, canvas.height] = size();
      pictureChanged();
    },
    resize(width, height) {
      [wrap.clientWidth, wrap.clientHeight] = [width, height];
      pageResized();
    },
    /** Where the game's 4:3 picture lands, without the engine's black bars. */
    picture() {
      const [w, h] = size();
      const inner = Math.min(canvas.width, (canvas.height * 4) / 3);
      return [Math.round((inner * w) / canvas.width), Math.round((inner * 0.75 * h) / canvas.height)];
    },
  };
}

test("until the engine starts, the canvas is the size the engine paints for", async () => {
  const page = await open({ mode: "pixel-perfect" });
  assert.deepEqual(page.size(), [1100, 700]);
});

test("the setting is read, and each mode puts the picture where it says", async () => {
  for (const [mode, expected] of [
    ["fit", [800, 600]],
    ["stretch", [800, 700]],
    ["pixel-perfect", [640, 480]],
  ]) {
    const page = await open({ mode });
    assert.deepEqual(page.calls, ["getConfig"]);
    page.start();
    assert.deepEqual(page.picture(), expected, mode);
  }
});

test("pixel-perfect counts screen pixels, and fits a page smaller than the game", async () => {
  const scaled = await open({ mode: "pixel-perfect", dpr: 1.5 });
  scaled.start();
  // Three screen pixels per game pixel: 960x720 of them, 640x480 of the page's.
  assert.deepEqual(scaled.picture(), [640, 480]);

  const small = await open({ mode: "pixel-perfect", page: [300, 300] });
  small.start();
  assert.deepEqual(small.picture(), [300, 225]);
});

test("the picture follows the page when it is resized", async () => {
  const page = await open({ mode: "fit" });
  page.start();
  page.resize(400, 700);
  assert.deepEqual(page.picture(), [400, 300]);
});

test("after the page is left Astra has its keyboard back, and the game waits without sound", async () => {
  const page = await open({ mode: "fit" });
  const engine = page.window.Module;
  engine.ENV = {};
  for (const step of engine.preRun) step();
  assert.equal(engine.ENV.SDL_EMSCRIPTEN_KEYBOARD_ELEMENT, "#canvas", "the engine asks its own picture for keys");
  assert.deepEqual(page.keys, ["keydown", "keyup"]);
  assert.equal(engine.preMainLoop(), true);

  const sound = { state: "running" };
  sound.suspend = async () => (sound.state = "suspended");
  sound.resume = async () => (sound.state = "running");
  engine.SDL2 = { audioContext: sound };
  page.window.__astraPluginCleanup.doom();
  assert.deepEqual(page.keys, []);
  assert.equal(sound.state, "suspended");
  assert.equal(engine.preMainLoop(), false, "no frame is drawn while the page is closed");
});
