(function () {
  "use strict";

  var PLUGIN_ID = "doom";

  var astra =
    window.__astraPluginBridge && window.__astraPluginBridge[PLUGIN_ID];
  if (!astra) {
    console.error("[doom] Bridge not found");
    return;
  }

  var root =
    (document.currentScript && document.currentScript.parentElement) ||
    document.querySelector("[data-contribution-id='doom-page']") ||
    document.querySelector("[data-plugin-id='" + PLUGIN_ID + "']");
  if (!root) {
    console.error("[doom] Root container not found");
    return;
  }

  // ── CSS ────────────────────────────────────────────────────────
  var style = document.createElement("style");
  style.textContent =
    ".doom-wrap { width:100%; height:100%; background:#000; display:flex; align-items:center; justify-content:center; position:relative; overflow:hidden; }" +
    ".doom-wrap canvas { image-rendering:pixelated; outline:none; cursor:crosshair; display:block; flex-shrink:0; }" +
    ".doom-loading { position:absolute; color:#c33; font-family:'Impact',sans-serif; text-transform:uppercase; font-size:32px; letter-spacing:3px; pointer-events:none; z-index:1; }";
  document.head.appendChild(style);

  // ── DOM ────────────────────────────────────────────────────────
  root.innerHTML =
    '<div class="doom-wrap"><div class="doom-loading">Loading DOOM...</div></div>';
  var wrap = root.querySelector(".doom-wrap");
  var loadingEl = root.querySelector(".doom-loading");

  // ── State ──────────────────────────────────────────────────────
  var gameFocused = false;

  // ── Sizing the picture (Scale Mode) ────────────────────────────
  // The engine runs "fullscreen": it paints for the size of the WINDOW, a 4:3
  // picture in the middle with black bars. The page is smaller than the window,
  // and a canvas the size of the page showed only a corner of that picture. So
  // the canvas gets the window's size while the engine starts, and afterwards
  // CSS sizes the canvas so that the PICTURE lands where the mode wants it. The
  // bars hang over the edge of the page, where `.doom-wrap` cuts them off.
  //
  // The setting arrives from the backend, so the page starts as "fit" and is
  // laid out again when the answer comes.
  var scaleMode = "fit";

  function setSize(c, width, height) {
    c.style.setProperty("width", width + "px", "important");
    c.style.setProperty("height", height + "px", "important");
  }

  function applyScale() {
    var c = wrap.querySelector("canvas");
    if (!c) return;
    if (!c.dataset.engineSized) {
      setSize(c, window.innerWidth, window.innerHeight);
      return;
    }
    var pageW = wrap.clientWidth;
    var pageH = wrap.clientHeight;
    if (!pageW || !pageH) return; // the page is hidden and has no size
    var pictureW = Math.min(c.width, (c.height * 4) / 3);
    var pictureH = (pictureW * 3) / 4;
    var sx = Math.min(pageW / pictureW, pageH / pictureH);
    var sy = sx;
    if (scaleMode === "stretch") {
      sx = pageW / pictureW;
      sy = pageH / pictureH;
    } else if (scaleMode === "pixel-perfect") {
      // A whole number of screen pixels per game pixel (the game is 320 wide),
      // so count the display's own scale.
      var dpr = window.devicePixelRatio || 1;
      var times = Math.floor(Math.min(pageW / 320, pageH / 240) * dpr);
      // A page smaller than one picture cannot show it at 1:1: leave it fitted.
      if (times >= 1) sx = sy = (320 * times) / dpr / pictureW;
    }
    setSize(c, c.width * sx, c.height * sy);
  }

  // The engine gives the canvas its size when it starts, long after this script
  // runs, and again when the window changes.
  function onPictureSize() {
    var c = wrap.querySelector("canvas");
    if (c) c.dataset.engineSized = "1";
    applyScale();
  }

  var resizeWatch = new ResizeObserver(applyScale);
  var pictureWatch = new MutationObserver(onPictureSize);

  // ── Keyboard: preventDefault only (no stopPropagation) ─────────
  // Emscripten SDL needs events to propagate to its own handlers.
  // We only preventDefault to stop Astra hotkeys from firing.
  function onKeyDown(e) {
    if (gameFocused) e.preventDefault();
  }
  function onKeyUp(e) {
    if (gameFocused) e.preventDefault();
  }
  document.addEventListener("keydown", onKeyDown, true);
  document.addEventListener("keyup", onKeyUp, true);

  // ── Prevent Emscripten from requesting fullscreen ──────────────
  var origRequestFullscreen = Element.prototype.requestFullscreen;
  Element.prototype.requestFullscreen = function () {
    return Promise.resolve();
  };

  // ── Base URL ───────────────────────────────────────────────────
  function getBaseUrl() {
    var scripts = document.querySelectorAll("script[src]");
    for (var i = 0; i < scripts.length; i++) {
      var src = scripts[i].getAttribute("src") || "";
      if (src.indexOf(PLUGIN_ID + "/doom.js") !== -1) {
        return src.replace("doom.js", "");
      }
    }
    return "http://astra-plugin.localhost/" + PLUGIN_ID + "/";
  }

  // The engine lives on when the page is left, so the game waits there: no frames, no sound.
  // Asked before every frame, because it may only finish loading after the page is left.
  function letEngineRun(on) {
    if (window.Module) window.Module.doomIsOpen = on;
    var sound = window.Module && window.Module.SDL2 && window.Module.SDL2.audioContext;
    if (sound && (sound.state === "running") !== on) {
      (on ? sound.resume() : sound.suspend()).catch(function () {});
    }
    return on;
  }

  // ── Check if DOOM was already loaded (persisted across tab switches) ──
  var holder = document.getElementById("doom-persist");
  if (holder && holder.querySelector("canvas")) {
    // Restore persisted canvas
    var canvas = holder.querySelector("canvas");
    wrap.appendChild(canvas);
    letEngineRun(true);
    canvas.focus();
    gameFocused = true;
    loadingEl.style.display = "none";
  } else {
    // ── First load: create canvas and load Emscripten module ─────
    var canvas = document.createElement("canvas");
    canvas.id = "canvas";
    canvas.tabIndex = 0;
    canvas.width = 640;
    canvas.height = 400;
    wrap.appendChild(canvas);

    var base = getBaseUrl();

    window.Module = {
      canvas: canvas,
      // The engine takes the keys of the whole window unless told otherwise, and keeps them
      // after the page is left: nobody could type in Astra until it was restarted.
      preRun: [
        function () {
          window.Module.ENV.SDL_EMSCRIPTEN_KEYBOARD_ELEMENT = "#canvas";
        },
      ],
      doomIsOpen: true,
      preMainLoop: function () {
        // Only an open page may start the sound, and browsers allow it after a key or click.
        return window.Module.doomIsOpen || letEngineRun(false);
      },
      print: function (text) {
        console.log("[doom]", text);
      },
      printErr: function (text) {
        console.error("[doom]", text);
      },
      locateFile: function (path) {
        return base + path;
      },
      onRuntimeInitialized: function () {
        loadingEl.style.display = "none";
        canvas.focus();
        gameFocused = true;
      },
    };

    var script = document.createElement("script");
    script.src = base + "chocolate-doom.js";
    script.onerror = function () {
      loadingEl.textContent = "Failed to load DOOM";
    };
    document.head.appendChild(script);

    // Fallback: hide loading after 5s
    setTimeout(function () {
      if (loadingEl) loadingEl.style.display = "none";
      canvas.focus();
      gameFocused = true;
    }, 5000);
  }

  resizeWatch.observe(wrap);
  pictureWatch.observe(wrap.querySelector("canvas"), {
    attributes: true,
    attributeFilter: ["width", "height"],
  });
  applyScale();
  astra
    .callBackend("getConfig", {})
    .then(function (config) {
      if (config && config.scale_mode) scaleMode = config.scale_mode;
      applyScale();
    })
    .catch(function (err) {
      console.warn("[doom] Could not read the settings:", err);
    });

  // ── Focus handling ─────────────────────────────────────────────
  wrap.addEventListener("click", function () {
    var c = wrap.querySelector("canvas");
    if (c) { c.focus(); gameFocused = true; }
  });
  wrap.addEventListener("focusin", function () { gameFocused = true; });
  wrap.addEventListener("focusout", function () { gameFocused = false; });

  // ── Cleanup: persist canvas instead of destroying ──────────────
  // Astra's bridge made this object and lets nobody replace it: assigning to it throws.
  if (!window.__astraPluginCleanup) window.__astraPluginCleanup = {};
  window.__astraPluginCleanup[PLUGIN_ID] = function () {
    resizeWatch.disconnect();
    pictureWatch.disconnect();
    document.removeEventListener("keydown", onKeyDown, true);
    document.removeEventListener("keyup", onKeyUp, true);

    // Restore original requestFullscreen
    if (origRequestFullscreen) {
      Element.prototype.requestFullscreen = origRequestFullscreen;
    }

    letEngineRun(false);

    // Move canvas to hidden persist holder instead of destroying
    var c = wrap ? wrap.querySelector("canvas") : null;
    if (c) {
      var h = document.getElementById("doom-persist");
      if (!h) {
        h = document.createElement("div");
        h.id = "doom-persist";
        h.style.display = "none";
        document.body.appendChild(h);
      }
      h.appendChild(c);
    }

    if (style.parentNode) style.parentNode.removeChild(style);
    root.innerHTML = "";
    // Do NOT delete window.Module — keep WASM instance alive
  };
})();
