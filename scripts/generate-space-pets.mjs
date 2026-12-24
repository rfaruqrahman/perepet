import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const PROJECT_ROOT = path.resolve(__dirname, "..");
const ASSETS_BASE = path.join(PROJECT_ROOT, "src", "assets", "space");
const PREVIEW_OUT = process.argv[2] || null;

// Shared chunky retro pixel spec across ALL Perepet packs (32x32 -> 64x64, baseline row 61)
const ART_SIZE = 32;
const EXPORT_SCALE = 2;
const FRAME_SIZE = ART_SIZE * EXPORT_SCALE;
const ART_BASELINE_Y = 30;
const BASELINE_Y = ART_BASELINE_Y * EXPORT_SCALE;

const SHARED = {
  OUTLINE: "#3B2314",
  INK: "#23130C",
  WHITE: "#FFF9F0",
  BLUSH: "#F08C82",
  SPARKLE: "#FFE57F",
  ZZZ_FILL: "#FFF6E5",
  SHADOW: "#23130C",
};

const ASTRO_PAL = {
  ...SHARED,
  SUIT: "#F5F7FA",    // Crisp spacesuit white
  SUIT_DK: "#BFCAD6", // Suit metallic shadow
  VISOR: "#2D3B5E",   // Deep cosmic helmet visor
  GOLD: "#F7C548",    // Reflective golden visor shine
  RED: "#E85642",     // Classic NASA-inspired mission stripe!
};

const ALIEN_PAL = {
  ...SHARED,
  SKIN: "#7DE058",    // Classic playful lime Martian green!
  SKIN_HI: "#B8F788", // Highlight
  SKIN_DK: "#4AA836", // Shade
  SUIT: "#7D5CE0",    // Cosmic purple jumpsuit
  BULB: "#FFE85C",    // Glowing yellow antenna bulbs!
};

const UFO_PAL = {
  ...SHARED,
  DOME: "#8CE8FF",    // Glowing cyan glass cockpit dome
  DOME_HI: "#E0FAFF", // Glass glint
  PILOT: "#7DE058",   // Tiny green alien pilot peeking inside!
  METAL: "#B8C7D9",   // Classic chrome flying saucer hull
  METAL_DK: "#76879E",// Hull underside shadow
  LIGHT_R: "#FF5C5C", // Blinking rim light red
  LIGHT_Y: "#FFE55C", // Blinking rim light yellow
};

const STAR_PAL = {
  ...SHARED,
  GOLD: "#FFD43B",    // Warm radiant star gold
  GOLD_HI: "#FFF29E", // Twinkling shine
  GOLD_DK: "#DE9518", // Cozy amber shade
};

const SATURN_PAL = {
  ...SHARED,
  BODY: "#F5B873",    // Warm butterscotch-peach gas giant
  BAND: "#D98448",    // Atmospheric planet band!
  BODY_HI: "#FFE0AE", // Sunlit highlight
  RING: "#73D6E8",    // Iconic tilted turquoise planet ring!
  RING_HI: "#C4F5FF", // Ring sparkle highlight
};

const MOON_PAL = {
  ...SHARED,
  MOON: "#FFF099",    // Dreamy butter-yellow crescent moon!
  MOON_HI: "#FFFCE0", // Highlight
  MOON_DK: "#DEC054", // Soft crater & shade
  CAP: "#5975C7",     // Cozy sleepy-blue nightcap!
};

function hexToRgba(hex, alpha = 255) {
  const clean = hex.replace("#", "");
  return [
    parseInt(clean.slice(0, 2), 16),
    parseInt(clean.slice(2, 4), 16),
    parseInt(clean.slice(4, 6), 16),
    alpha,
  ];
}

class ArtGrid {
  constructor(width = ART_SIZE, height = ART_SIZE) {
    this.width = width;
    this.height = height;
    this.data = new Uint8Array(width * height * 4);
  }
  inBounds(x, y) {
    return x >= 0 && y >= 0 && x < this.width && y < this.height;
  }
  px(x, y, hex, alpha = 255) {
    const ix = Math.round(x), iy = Math.round(y);
    if (!this.inBounds(ix, iy)) return;
    const i = (iy * this.width + ix) * 4;
    const [r, g, b, a] = hexToRgba(hex, alpha);
    this.data[i] = r; this.data[i + 1] = g; this.data[i + 2] = b; this.data[i + 3] = a;
  }
  alphaAt(x, y) {
    if (!this.inBounds(x, y)) return 0;
    return this.data[(y * this.width + x) * 4 + 3];
  }
  rect(x, y, w, h, hex, alpha = 255) {
    const x0 = Math.round(x), y0 = Math.round(y);
    const x1 = x0 + Math.round(w), y1 = y0 + Math.round(h);
    for (let py = y0; py < y1; py++) {
      for (let px = x0; px < x1; px++) this.px(px, py, hex, alpha);
    }
  }
  roundedRect(x, y, w, h, hex) {
    const x0 = Math.round(x), y0 = Math.round(y), rw = Math.round(w), rh = Math.round(h);
    this.rect(x0 + 1, y0, rw - 2, rh, hex);
    this.rect(x0, y0 + 1, rw, rh - 2, hex);
  }
  outline(hex = SHARED.OUTLINE) {
    const border = [];
    for (let y = 0; y < this.height; y++) {
      for (let x = 0; x < this.width; x++) {
        if (this.alphaAt(x, y) === 255) continue;
        if (
          this.alphaAt(x - 1, y) === 255 ||
          this.alphaAt(x + 1, y) === 255 ||
          this.alphaAt(x, y - 1) === 255 ||
          this.alphaAt(x, y + 1) === 255
        ) border.push([x, y]);
      }
    }
    for (const [x, y] of border) this.px(x, y, hex, 255);
  }
  shadow(cx, y, halfW) {
    const x0 = Math.round(cx - halfW), x1 = Math.round(cx + halfW);
    for (let x = x0; x <= x1; x++) {
      if (this.inBounds(x, y) && this.alphaAt(x, y) === 0) {
        this.px(x, y, SHARED.SHADOW, x === x0 || x === x1 ? 36 : 68);
      }
    }
  }
  upscale(scale = EXPORT_SCALE) {
    const outW = this.width * scale, outH = this.height * scale;
    const out = new Uint8Array(outW * outH * 4);
    for (let y = 0; y < this.height; y++) {
      for (let x = 0; x < this.width; x++) {
        const si = (y * this.width + x) * 4;
        const r = this.data[si], g = this.data[si + 1], b = this.data[si + 2], a = this.data[si + 3];
        if (a === 0) continue;
        for (let sy = 0; sy < scale; sy++) {
          for (let sx = 0; sx < scale; sx++) {
            const di = ((y * scale + sy) * outW + (x * scale + sx)) * 4;
            out[di] = r; out[di + 1] = g; out[di + 2] = b; out[di + 3] = a;
          }
        }
      }
    }
    return { width: outW, height: outH, data: out };
  }
}

function drawShinyEyes(g, lx, rx, ey, style, irisHex = SHARED.INK) {
  if (style === "open" || style === "wide") {
    g.rect(lx, ey, 2, 2, irisHex); g.px(lx, ey, SHARED.WHITE);
    g.rect(rx, ey, 2, 2, irisHex); g.px(rx, ey, SHARED.WHITE);
  } else if (style === "blink" || style === "sleep") {
    g.rect(lx, ey + 1, 2, 1, SHARED.INK);
    g.rect(rx, ey + 1, 2, 1, SHARED.INK);
  } else if (style === "happy") {
    g.px(lx, ey + 1, SHARED.INK); g.px(lx + 1, ey, SHARED.INK);
    g.px(rx, ey, SHARED.INK); g.px(rx + 1, ey + 1, SHARED.INK);
  }
}

function drawSparkles(g, y0 = 6) {
  g.px(5, y0 + 2, SHARED.SPARKLE);
  g.px(26, y0, SHARED.SPARKLE);
  g.px(27, y0 + 3, SHARED.SPARKLE);
}

function drawZzzFrame(step) {
  const g = new ArtGrid();
  const drawZ = (x, y, big) => {
    if (big) {
      g.rect(x, y, 3, 1, SHARED.ZZZ_FILL);
      g.px(x + 1, y + 1, SHARED.ZZZ_FILL);
      g.rect(x, y + 2, 3, 1, SHARED.ZZZ_FILL);
    } else {
      g.rect(x, y, 2, 1, SHARED.ZZZ_FILL);
      g.rect(x, y + 1, 2, 1, SHARED.ZZZ_FILL);
    }
  };
  if (step === 0) drawZ(23, 12, false);
  else if (step === 1) { drawZ(23, 11, false); drawZ(25, 8, true); }
  else { drawZ(22, 12, false); drawZ(24, 9, false); drawZ(26, 6, true); }
  g.outline(SHARED.OUTLINE);
  return g;
}

// ============================================================================
// 1. ASTRONAUT — Chunky white spacesuit, golden visor, red mission stripe & jetpack!
// ============================================================================
function drawAstronaut(opts = {}) {
  const {
    facing = "front", dy = 0, sit = false, sleep = false,
    eye = "open", legs = "stand", arms = "rest",
    sparkle = false, showShadow = true,
  } = opts;
  const g = new ArtGrid();
  const P = ASTRO_PAL;

  if (sleep) {
    const by = 21 + dy;
    const sh = 30 - by;
    g.roundedRect(8, by, 16, sh, P.SUIT);
    g.rect(9, by + sh - 2, 14, 2, P.SUIT_DK);
    g.roundedRect(17, by + 2, 6, 5, P.VISOR);
    g.rect(19, by + 4, 2, 1, P.GOLD);
    g.rect(10, by + 3, 4, 2, P.RED);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 9);
    return g;
  }

  if (facing === "side") {
    const by = 12 + dy;
    // Jetpack backpack on left!
    g.roundedRect(7, by + 7, 5, 8, P.SUIT_DK);
    g.rect(8, by + 9, 2, 2, P.RED);
    // Big oversized round space helmet + visor facing right!
    g.roundedRect(10, by, 13, 10, P.SUIT);
    g.roundedRect(15, by + 2, 8, 6, P.VISOR);
    g.rect(16, by + 3, 2, 2, P.GOLD); // Reflective gold glint!
    g.px(20, by + 4, P.GOLD);
    // Chubby spacesuit body + mission belt
    g.roundedRect(11, by + 9, 10, 7, P.SUIT);
    g.rect(11, by + 11, 10, 2, P.RED);
    // Chunky moon boots!
    if (legs === "walkA") {
      g.rect(11, by + 15, 4, 3, P.SUIT_DK);
      g.rect(17, by + 15, 4, 3, P.SUIT);
    } else if (legs === "walkB") {
      g.rect(13, by + 15, 4, 3, P.SUIT);
      g.rect(16, by + 15, 4, 3, P.SUIT_DK);
    } else {
      g.rect(11, by + 15, 4, 3, P.SUIT);
      g.rect(17, by + 15, 4, 3, P.SUIT);
    }
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 7);
    return g;
  }

  const by = (sit ? 13 : 12) + dy;
  const fy = dy < 0 ? 27 + dy : 27;

  // Tiny helmet comms antenna!
  g.rect(15, by - 3, 2, 3, P.SUIT_DK);
  g.rect(15, by - 4, 2, 2, P.RED);

  // Oversized round white space helmet + dark cosmic visor with glowing golden eyes!
  g.roundedRect(9, by, 14, 10, P.SUIT);
  g.roundedRect(11, by + 2, 10, 6, P.VISOR);
  g.px(12, by + 2, P.WHITE); // Visor glass shine
  if (eye === "happy") {
    g.px(13, by + 5, P.GOLD); g.px(14, by + 4, P.GOLD);
    g.px(17, by + 4, P.GOLD); g.px(18, by + 5, P.GOLD);
  } else if (eye === "blink") {
    g.rect(13, by + 5, 2, 1, P.GOLD);
    g.rect(17, by + 5, 2, 1, P.GOLD);
  } else {
    g.rect(13, by + 4, 2, 2, P.GOLD);
    g.rect(17, by + 4, 2, 2, P.GOLD);
  }

  // Spacesuit torso + chest control module + red stripe!
  const bodyH = Math.min(7, 29 - (by + 9));
  g.roundedRect(10, by + 9, 12, bodyH, P.SUIT);
  g.rect(10, by + 10, 12, 2, P.RED);
  g.rect(14, by + 10, 4, 3, P.SUIT_DK);
  g.px(15, by + 11, P.GOLD);

  if (arms === "up") {
    g.rect(6, by + 7, 4, 3, P.SUIT);
    g.rect(22, by + 7, 4, 3, P.SUIT);
  } else {
    g.rect(7, by + 10, 3, 4, P.SUIT_DK);
    g.rect(22, by + 10, 3, 4, P.SUIT_DK);
  }

  // Moon boots
  if (sit) {
    g.rect(10, 28, 4, 2, P.SUIT_DK);
    g.rect(18, 28, 4, 2, P.SUIT_DK);
  } else if (legs === "flailA" || legs === "flailB") {
    const f = legs === "flailA" ? 0 : 1;
    g.rect(10, fy + f, 4, 2, P.SUIT_DK);
    g.rect(18, fy + 1 - f, 4, 2, P.SUIT_DK);
  } else {
    g.rect(10, fy, 4, 3, P.SUIT_DK);
    g.rect(18, fy, 4, 3, P.SUIT_DK);
  }

  g.outline(P.OUTLINE);
  if (sparkle) drawSparkles(g, by - 4);
  if (showShadow) g.shadow(16, ART_BASELINE_Y, 7);
  return g;
}

// ============================================================================
// 2. ALIEN — Playful lime-green Martian with glowing twin antennae & purple suit!
// ============================================================================
function drawAlien(opts = {}) {
  const {
    facing = "front", dy = 0, sit = false, sleep = false,
    eye = "open", mouth = "normal", legs = "stand", arms = "rest",
    sparkle = false, showShadow = true,
  } = opts;
  const g = new ArtGrid();
  const P = ALIEN_PAL;

  if (sleep) {
    const by = 21 + dy;
    const sh = 30 - by;
    g.roundedRect(9, by, 14, sh, P.SKIN);
    g.rect(11, by - 3, 2, 3, P.SKIN_DK); g.rect(10, by - 4, 3, 2, P.BULB);
    g.rect(19, by - 3, 2, 3, P.SKIN_DK); g.rect(19, by - 4, 3, 2, P.BULB);
    g.rect(12, by + 4, 2, 1, P.INK); g.rect(18, by + 4, 2, 1, P.INK);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 8);
    return g;
  }

  const by = (sit ? 15 : 14) + dy;
  const fy = dy < 0 ? 27 + dy : 27;

  // 1. Iconic twin bouncy ANTENNAE with glowing yellow bulbs!
  g.rect(11, by - 4, 2, 4, P.SKIN_DK); g.rect(10, by - 5, 3, 2, P.BULB);
  g.rect(19, by - 4, 2, 4, P.SKIN_DK); g.rect(19, by - 5, 3, 2, P.BULB);

  // 2. Big cute oval green Martian head + cosmic purple space jumpsuit!
  g.roundedRect(8, by, 16, 9, P.SKIN);
  g.rect(11, by + 1, 10, 2, P.SKIN_HI);
  const bodyH = Math.min(7, 29 - (by + 8));
  g.roundedRect(10, by + 8, 12, bodyH, P.SUIT);
  g.rect(14, by + 9, 4, 2, P.BULB); // Belt emblem!

  if (arms === "up") {
    g.rect(6, by + 6, 3, 3, P.SKIN);
    g.rect(23, by + 6, 3, 3, P.SKIN);
  } else {
    g.rect(7, by + 9, 3, 3, P.SKIN_DK);
    g.rect(22, by + 9, 3, 3, P.SKIN_DK);
  }

  // 3. Big glossy alien eyes (extra expressive!)
  if (facing === "side") {
    g.rect(19, by + 3, 3, 3, P.INK); g.px(19, by + 3, P.WHITE);
    g.px(18, by + 6, P.BLUSH);
    if (legs === "walkA") {
      g.rect(11, fy, 3, 3, P.SUIT);
      g.rect(18, fy - 1, 3, 3, P.SKIN);
    } else if (legs === "walkB") {
      g.rect(13, fy - 1, 3, 3, P.SKIN);
      g.rect(16, fy, 3, 3, P.SUIT);
    } else {
      g.rect(11, fy, 3, 3, P.SKIN);
      g.rect(18, fy, 3, 3, P.SKIN);
    }
  } else {
    if (eye === "open" || eye === "wide") {
      g.rect(10, by + 3, 3, 3, P.INK); g.px(10, by + 3, P.WHITE);
      g.rect(19, by + 3, 3, 3, P.INK); g.px(19, by + 3, P.WHITE);
    } else {
      drawShinyEyes(g, 11, 19, by + 4, eye);
    }
    g.px(10, by + 6, P.BLUSH); g.px(21, by + 6, P.BLUSH);
    if (mouth === "happy") {
      g.rect(14, by + 6, 4, 2, P.INK);
      g.px(15, by + 7, P.BLUSH); g.px(16, by + 7, P.BLUSH);
    } else if (mouth === "surprised") {
      g.rect(15, by + 6, 2, 2, P.INK);
    } else {
      g.rect(14, by + 6, 4, 1, P.INK);
    }
    if (sit) {
      g.rect(10, 28, 4, 2, P.SKIN_DK);
      g.rect(18, 28, 4, 2, P.SKIN_DK);
    } else if (legs === "flailA" || legs === "flailB") {
      const f = legs === "flailA" ? 0 : 1;
      g.rect(11, fy + f, 3, 2, P.SKIN);
      g.rect(18, fy + 1 - f, 3, 2, P.SKIN);
    } else {
      g.rect(11, fy, 3, 3, P.SKIN);
      g.rect(18, fy, 3, 3, P.SKIN);
    }
  }

  g.outline(P.OUTLINE);
  if (sparkle) drawSparkles(g, by - 5);
  if (showShadow) g.shadow(16, ART_BASELINE_Y, 6);
  return g;
}

// ============================================================================
// 3. UFO — Retro chrome flying saucer with cyan dome, tiny alien pilot & blinking lights!
// ============================================================================
function drawUfo(opts = {}) {
  const {
    dy = 0, sit = false, sleep = false,
    eye = "open", phase = 0,
    sparkle = false, showShadow = true,
  } = opts;
  const g = new ArtGrid();
  const P = UFO_PAL;

  if (sleep) {
    const by = 22 + dy;
    // Landed sleeping UFO saucer resting flat!
    g.roundedRect(10, by - 4, 12, 6, P.DOME);
    g.rect(12, by - 3, 4, 2, P.DOME_HI);
    g.roundedRect(5, by + 1, 22, 6, P.METAL);
    g.rect(7, by + 5, 18, 2, P.METAL_DK);
    g.rect(13, by - 1, 2, 1, P.INK); g.rect(17, by - 1, 2, 1, P.INK);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 10);
    return g;
  }

  const by = (sit ? 18 : 17) + dy;

  // 1. Glowing cyan glass cockpit dome + adorable tiny green pilot inside!
  g.roundedRect(10, by - 5, 12, 8, P.DOME);
  g.rect(11, by - 4, 3, 2, P.DOME_HI);
  g.roundedRect(13, by - 3, 6, 5, P.PILOT);
  if (eye === "blink") {
    g.px(14, by - 1, P.INK); g.px(17, by - 1, P.INK);
  } else {
    g.px(14, by - 2, P.INK); g.px(17, by - 2, P.INK);
  }

  // 2. Classic wide chrome flying saucer rim with BLINKING COLORFUL LIGHTS!
  g.roundedRect(4, by + 2, 24, 6, P.METAL);
  g.rect(6, by + 6, 20, 2, P.METAL_DK);
  const c1 = phase % 2 === 0 ? P.LIGHT_R : P.LIGHT_Y;
  const c2 = phase % 2 === 0 ? P.LIGHT_Y : P.LIGHT_R;
  g.rect(7, by + 4, 2, 2, c1);
  g.rect(15, by + 4, 2, 2, c2);
  g.rect(23, by + 4, 2, 2, c1);

  // 3. Cute tripod landing legs / hover tractor glow touching baseline cleanly (and lifting off on jump!)
  const legY = by + 8;
  const legH = dy < -1 ? 3 : Math.max(2, 30 - legY);
  g.rect(10, legY, 3, legH, P.METAL_DK);
  g.rect(19, legY, 3, legH, P.METAL_DK);
  g.rect(14, legY, 4, Math.max(2, legH - 1), P.DOME);

  g.outline(P.OUTLINE);
  if (sparkle) drawSparkles(g, by - 6);
  if (showShadow) g.shadow(16, ART_BASELINE_Y, 10);
  return g;
}

// ============================================================================
// 4. STAR — Cozy plump golden 5-pointed chibi star with rosy blush & cute feet!
// ============================================================================
function drawStar(opts = {}) {
  const {
    facing = "front", dy = 0, sit = false, sleep = false,
    eye = "open", mouth = "normal", legs = "stand",
    sparkle = false, showShadow = true,
  } = opts;
  const g = new ArtGrid();
  const P = STAR_PAL;

  if (sleep) {
    const by = 21 + dy;
    const sh = 30 - by;
    g.rect(14, by - 3, 4, 3, P.GOLD);
    g.roundedRect(7, by, 18, sh, P.GOLD);
    g.rect(9, by + 1, 8, 2, P.GOLD_HI);
    g.rect(8, by + sh - 2, 16, 2, P.GOLD_DK);
    g.rect(12, by + 4, 2, 1, P.INK); g.rect(18, by + 4, 2, 1, P.INK);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 9);
    return g;
  }

  const by = (sit ? 15 : 14) + dy;
  const fy = dy < 0 ? 27 + dy : 27;

  // Classic plump 5-POINTED COZY STAR silhouette!
  g.rect(15, by - 5, 2, 3, P.GOLD);   // Top star peak
  g.rect(13, by - 3, 6, 3, P.GOLD);
  g.rect(11, by - 1, 10, 3, P.GOLD);
  // Wide left & right star arms!
  g.roundedRect(5, by + 1, 22, 6, P.GOLD);
  g.roundedRect(8, by + 5, 16, 7, P.GOLD);
  g.rect(13, by - 1, 6, 3, P.GOLD_HI);
  g.rect(9, by + 10, 14, 2, P.GOLD_DK);

  if (facing === "side") {
    g.rect(19, by + 4, 2, 2, P.INK); g.px(19, by + 4, P.WHITE);
    g.px(18, by + 7, P.BLUSH);
    if (legs === "walkA") {
      g.rect(10, fy, 4, 3, P.GOLD_DK);
      g.rect(18, fy - 1, 4, 3, P.GOLD);
    } else if (legs === "walkB") {
      g.rect(12, fy - 1, 4, 3, P.GOLD);
      g.rect(16, fy, 4, 3, P.GOLD_DK);
    } else {
      g.rect(10, fy, 4, 3, P.GOLD);
      g.rect(18, fy, 4, 3, P.GOLD);
    }
  } else {
    drawShinyEyes(g, 11, 19, by + 4, eye);
    g.px(10, by + 7, P.BLUSH); g.px(21, by + 7, P.BLUSH);
    if (mouth === "happy") {
      g.rect(14, by + 7, 4, 2, P.BLUSH);
      g.rect(14, by + 7, 4, 1, P.INK);
    } else if (mouth === "surprised") {
      g.rect(15, by + 7, 2, 2, P.INK);
    } else {
      g.px(14, by + 7, P.INK); g.px(15, by + 8, P.INK); g.px(16, by + 8, P.INK); g.px(17, by + 7, P.INK);
    }
    // Lower two star points as cute stubby star-feet!
    if (sit) {
      g.rect(9, 28, 5, 2, P.GOLD_DK);
      g.rect(18, 28, 5, 2, P.GOLD_DK);
    } else if (legs === "flailA" || legs === "flailB") {
      const f = legs === "flailA" ? 0 : 1;
      g.rect(10, fy + f, 4, 2, P.GOLD);
      g.rect(18, fy + 1 - f, 4, 2, P.GOLD);
    } else {
      g.rect(10, fy, 4, 3, P.GOLD);
      g.rect(18, fy, 4, 3, P.GOLD);
    }
  }

  g.outline(P.OUTLINE);
  if (sparkle) drawSparkles(g, by - 5);
  if (showShadow) g.shadow(16, ART_BASELINE_Y, 7);
  return g;
}

// ============================================================================
// 5. SATURN — Warm butterscotch banded planet with iconic tilted turquoise ring!
// ============================================================================
function drawSaturn(opts = {}) {
  const {
    facing = "front", dy = 0, sit = false, sleep = false,
    eye = "open", mouth = "normal", legs = "stand",
    sparkle = false, showShadow = true,
  } = opts;
  const g = new ArtGrid();
  const P = SATURN_PAL;

  if (sleep) {
    const by = 21 + dy;
    const sh = 30 - by;
    g.roundedRect(9, by, 14, sh, P.BODY);
    g.rect(5, by + 4, 22, 2, P.RING);
    g.rect(12, by + 3, 2, 1, P.INK); g.rect(18, by + 3, 2, 1, P.INK);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 9);
    return g;
  }

  const by = (sit ? 15 : 14) + dy;
  const bh = Math.min(13, 28 - by);

  // Back tilted turquoise ring emerging left-up!
  g.rect(4, by + 1, 6, 3, P.RING);
  g.rect(6, by + 2, 4, 2, P.RING_HI);

  // Plump round butterscotch Saturn sphere with warm bands!
  g.roundedRect(9, by, 14, bh, P.BODY);
  g.rect(11, by + 1, 8, 2, P.BODY_HI);
  g.rect(9, by + 2, 14, 2, P.BAND);
  g.rect(10, by + bh - 3, 12, 2, P.BAND);

  // Front tilted turquoise planet ring sweeping across belly & right-down!
  g.rect(7, by + 6, 8, 2, P.RING);
  g.rect(14, by + 7, 9, 2, P.RING);
  g.rect(21, by + 8, 7, 3, P.RING);
  g.rect(10, by + 6, 5, 1, P.RING_HI); g.rect(22, by + 8, 4, 1, P.RING_HI);

  // Tiny cute planetary base/feet resting at baseline!
  const fy = dy < 0 ? 27 + dy : 27;
  if (facing === "side") {
    g.rect(19, by + 3, 2, 2, P.INK); g.px(19, by + 3, P.WHITE);
    g.px(18, by + 5, P.BLUSH);
    const s = legs === "walkA" ? 0 : 1;
    g.rect(11 + s, fy, 3, 3, P.BAND);
    g.rect(18 - s, fy, 3, 3, P.BODY);
  } else {
    drawShinyEyes(g, 11, 19, by + 3, eye);
    g.px(10, by + 5, P.BLUSH); g.px(21, by + 5, P.BLUSH);
    if (mouth === "happy") {
      g.rect(14, by + 5, 4, 2, P.BLUSH);
      g.rect(14, by + 5, 4, 1, P.INK);
    } else if (mouth === "surprised") {
      g.rect(15, by + 5, 2, 2, P.INK);
    } else {
      g.rect(15, by + 5, 2, 1, P.INK);
    }
    if (sit) {
      g.rect(11, 28, 3, 2, P.BAND);
      g.rect(18, 28, 3, 2, P.BAND);
    } else {
      g.rect(11, fy, 3, 3, P.BAND);
      g.rect(18, fy, 3, 3, P.BAND);
    }
  }

  g.outline(P.OUTLINE);
  if (sparkle) drawSparkles(g, by - 4);
  if (showShadow) g.shadow(16, ART_BASELINE_Y, 8);
  return g;
}

// ============================================================================
// 6. MOON — Dreamy butter-yellow crescent moon wearing a cozy sleepy-blue nightcap!
// ============================================================================
function drawMoon(opts = {}) {
  const {
    facing = "front", dy = 0, sit = false, sleep = false,
    eye = "open", mouth = "normal", legs = "stand",
    sparkle = false, showShadow = true,
  } = opts;
  const g = new ArtGrid();
  const P = MOON_PAL;

  if (sleep) {
    const by = 21 + dy;
    const sh = 30 - by;
    g.roundedRect(8, by, 16, sh, P.MOON);
    g.rect(9, by - 2, 7, 4, P.CAP); g.rect(7, by - 1, 3, 2, P.WHITE);
    g.rect(15, by + 4, 2, 1, P.INK); g.rect(20, by + 4, 2, 1, P.INK);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 9);
    return g;
  }

  const by = (sit ? 14 : 13) + dy;
  const bh = Math.min(17, 30 - by);

  // Cozy sleepy-blue nightcap perched on top crescent horn with fluffy pom-pom!
  g.roundedRect(9, by - 3, 9, 4, P.CAP);
  g.rect(6, by - 1, 4, 3, P.CAP);
  g.rect(5, by + 1, 3, 3, P.WHITE); // Fluffy white pom-pom!

  // Iconic plump CRESCENT MOON silhouette (carved right-side inner arc!)
  g.roundedRect(9, by, 14, bh, P.MOON);
  // Carve crescent inner notch on the right side (rows by+3 .. by+9)
  g.rect(21, by + 2, 3, 6, P.MOON); // Clear then shape cleanly:
  // Better: build crescent directly cleanly from curved vertical strips!
  for (let y = 0; y < 32; y++) {
    // wipe only right notch x=20..24, y=by+3..by+8
    if (y >= by + 3 && y <= by + 8) {
      for (let x = 20; x <= 24; x++) {
        const idx = (y * 32 + x) * 4;
        g.data[idx] = 0; g.data[idx + 1] = 0; g.data[idx + 2] = 0; g.data[idx + 3] = 0;
      }
    }
  }
  // Curved glowing tips of crescent
  g.rect(20, by + 1, 4, 2, P.MOON);
  g.rect(20, by + 9, 4, 3, P.MOON);
  g.rect(10, by + 2, 4, 8, P.MOON_HI); // Soft moonlit highlight
  g.rect(10, by + bh - 3, 12, 3, P.MOON_DK);
  g.px(11, by + 10, P.MOON_DK); g.px(12, by + 11, P.MOON_DK); // Tiny cute moon crater!

  // Dreamy sweet moon face!
  if (facing === "side") {
    g.rect(16, by + 5, 2, 2, P.INK); g.px(16, by + 5, P.WHITE);
    g.px(15, by + 8, P.BLUSH);
    g.rect(17, by + 8, 2, 1, P.INK);
  } else {
    drawShinyEyes(g, 11, 17, by + 5, eye);
    g.px(10, by + 8, P.BLUSH); g.px(19, by + 8, P.BLUSH);
    if (mouth === "happy") {
      g.rect(13, by + 8, 4, 2, P.BLUSH);
      g.rect(13, by + 8, 4, 1, P.INK);
    } else if (mouth === "surprised") {
      g.rect(14, by + 8, 2, 2, P.INK);
    } else {
      g.rect(14, by + 8, 2, 1, P.INK);
    }
  }

  // Cute tiny moon wiggle on walk!
  if (legs === "walkA") {
    g.rect(11, by + bh - 2, 4, 2, P.MOON_DK);
  }

  g.outline(P.OUTLINE);
  if (sparkle) drawSparkles(g, by - 4);
  if (showShadow) g.shadow(16, ART_BASELINE_Y, 8);
  return g;
}

// ============================================================================
// STANDARD ANIMATION BUILDER + PNG ENCODER + STRICT VALIDATOR
// ============================================================================
function buildStandardAnimations(drawFn) {
  return {
    master: drawFn({ facing: "front", phase: 0 }),
    idle: [
      drawFn({ facing: "front", dy: 0, phase: 0 }),
      drawFn({ facing: "front", dy: 0, phase: 1 }),
      drawFn({ facing: "front", dy: 1, phase: 0 }),
      drawFn({ facing: "front", dy: 1, phase: 1 }),
      drawFn({ facing: "front", dy: 0, eye: "blink", phase: 0 }),
      drawFn({ facing: "front", dy: 0, phase: 1 }),
    ],
    walk: [
      drawFn({ facing: "side", dy: 0, legs: "walkA", phase: 0 }),
      drawFn({ facing: "side", dy: -1, legs: "stand", phase: 1 }),
      drawFn({ facing: "side", dy: 0, legs: "walkB", phase: 0 }),
      drawFn({ facing: "side", dy: 0, legs: "walkB", phase: 1 }),
      drawFn({ facing: "side", dy: -1, legs: "stand", phase: 0 }),
      drawFn({ facing: "side", dy: 0, legs: "walkA", phase: 1 }),
    ],
    sit: [
      drawFn({ facing: "front", dy: 0, phase: 0 }),
      drawFn({ facing: "front", dy: 1, sit: true, phase: 1 }),
      drawFn({ facing: "front", dy: 0, sit: true, phase: 0 }),
      drawFn({ facing: "front", dy: 0, sit: true, eye: "blink", phase: 1 }),
      drawFn({ facing: "front", dy: 0, sit: true, phase: 0 }),
      drawFn({ facing: "front", dy: 1, sit: true, phase: 1 }),
    ],
    sleep: [
      drawFn({ sleep: true, dy: 0 }),
      drawFn({ sleep: true, dy: 0 }),
      drawFn({ sleep: true, dy: 1 }),
      drawFn({ sleep: true, dy: 1 }),
      drawFn({ sleep: true, dy: 1 }),
      drawFn({ sleep: true, dy: 0 }),
    ],
    zzz: [drawZzzFrame(0), drawZzzFrame(1), drawZzzFrame(2)],
    jump: [
      drawFn({ facing: "front", dy: 1, eye: "blink", phase: 0 }),
      drawFn({ facing: "front", dy: -2, arms: "up", phase: 1, showShadow: false }),
      drawFn({ facing: "front", dy: -3, eye: "happy", mouth: "happy", arms: "up", phase: 0, showShadow: false }),
      drawFn({ facing: "front", dy: -2, arms: "up", phase: 1, showShadow: false }),
      drawFn({ facing: "front", dy: 1, eye: "happy", phase: 0 }),
      drawFn({ facing: "front", dy: 0, phase: 1 }),
    ],
    happy: [
      drawFn({ facing: "front", dy: 0, eye: "happy", mouth: "happy", arms: "up", phase: 0 }),
      drawFn({ facing: "front", dy: -2, eye: "happy", mouth: "happy", arms: "up", phase: 1, sparkle: true, showShadow: false }),
      drawFn({ facing: "front", dy: 0, eye: "happy", mouth: "happy", arms: "up", phase: 0, sparkle: true }),
      drawFn({ facing: "front", dy: -2, eye: "happy", mouth: "happy", arms: "up", phase: 1, sparkle: true, showShadow: false }),
      drawFn({ facing: "front", dy: 0, eye: "happy", mouth: "happy", phase: 0 }),
      drawFn({ facing: "front", dy: 0, phase: 1 }),
    ],
    drag: [
      drawFn({ facing: "front", dy: -1, eye: "wide", mouth: "surprised", arms: "up", legs: "flailA", phase: 0, showShadow: false }),
      drawFn({ facing: "front", dy: -1, eye: "wide", mouth: "surprised", arms: "up", legs: "flailB", phase: 1, showShadow: false }),
      drawFn({ facing: "front", dy: -1, eye: "wide", mouth: "surprised", arms: "up", legs: "flailA", phase: 0, showShadow: false }),
      drawFn({ facing: "front", dy: -1, eye: "wide", mouth: "surprised", arms: "up", legs: "flailB", phase: 1, showShadow: false }),
    ],
    fall: [
      drawFn({ facing: "front", dy: -1, eye: "wide", mouth: "surprised", arms: "up", legs: "flailA", phase: 0, showShadow: false }),
      drawFn({ facing: "front", dy: -1, eye: "wide", mouth: "surprised", arms: "up", legs: "flailB", phase: 1, showShadow: false }),
    ],
  };
}

function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) {
    c ^= buf[i];
    for (let k = 0; k < 8; k++) c = (c >>> 1) ^ (0xedb88320 & -(c & 1));
  }
  return (c ^ 0xffffffff) >>> 0;
}
function pngChunk(type, data) {
  const len = Buffer.alloc(4); len.writeUInt32BE(data.length, 0);
  const typeBuf = Buffer.from(type, "ascii");
  const crc = Buffer.alloc(4); crc.writeUInt32BE(crc32(Buffer.concat([typeBuf, data])), 0);
  return Buffer.concat([len, typeBuf, data, crc]);
}
function encodePng(width, height, rgba) {
  const sig = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0); ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8; ihdr[9] = 6;
  const raw = Buffer.alloc(height * (1 + width * 4));
  for (let y = 0; y < height; y++) {
    const rowStart = y * (1 + width * 4);
    raw[rowStart] = 0;
    Buffer.from(rgba.buffer, rgba.byteOffset + y * width * 4, width * 4).copy(raw, rowStart + 1);
  }
  return Buffer.concat([
    sig, pngChunk("IHDR", ihdr), pngChunk("IDAT", zlib.deflateSync(raw, { level: 9 })), pngChunk("IEND", Buffer.alloc(0)),
  ]);
}
function packHorizontalStrip(frames) {
  const upscaled = frames.map((f) => f.upscale(EXPORT_SCALE));
  const totalW = FRAME_SIZE * upscaled.length;
  const out = new Uint8Array(totalW * FRAME_SIZE * 4);
  upscaled.forEach((img, idx) => {
    const xOff = idx * FRAME_SIZE;
    for (let y = 0; y < FRAME_SIZE; y++) {
      for (let x = 0; x < FRAME_SIZE; x++) {
        const si = (y * FRAME_SIZE + x) * 4;
        const di = (y * totalW + (xOff + x)) * 4;
        out[di] = img.data[si]; out[di + 1] = img.data[si + 1];
        out[di + 2] = img.data[si + 2]; out[di + 3] = img.data[si + 3];
      }
    }
  });
  return { width: totalW, height: FRAME_SIZE, data: out, frames: upscaled };
}
function writePng(filePath, width, height, rgba) {
  fs.mkdirSync(path.dirname(filePath), { recursive: true });
  fs.writeFileSync(filePath, encodePng(width, height, rgba));
}

function validateStrip(name, strip, allowedPalette, { expectGrounded = true } = {}) {
  const errors = [];
  const allowedRgb = new Set(Object.values(allowedPalette).map((hex) => hex.toUpperCase()));
  let minX = 64, minY = 64, maxX = -1, maxY = -1;
  strip.frames.forEach((f, idx) => {
    let fMaxY = -1;
    for (let y = 0; y < FRAME_SIZE; y++) {
      for (let x = 0; x < FRAME_SIZE; x++) {
        const i = (y * FRAME_SIZE + x) * 4;
        const a = f.data[i + 3];
        if (a === 0) continue;
        const hex = `#${f.data[i].toString(16).padStart(2, "0")}${f.data[i + 1].toString(16).padStart(2, "0")}${f.data[i + 2].toString(16).padStart(2, "0")}`.toUpperCase();
        if (!allowedRgb.has(hex)) errors.push(`${name}[${idx}]: off-palette ${hex}`);
        if (a === 255) {
          if (x === 0 || x === FRAME_SIZE - 1 || y === 0 || y === FRAME_SIZE - 1) {
            errors.push(`${name}[${idx}]: clips edge at (${x},${y})`);
          }
          if (x < minX) minX = x; if (y < minY) minY = y;
          if (x > maxX) maxX = x; if (y > maxY) maxY = y;
          if (y > fMaxY) fMaxY = y;
        }
      }
    }
    if (expectGrounded && Math.abs(fMaxY - (BASELINE_Y + 1)) > 2) {
      errors.push(`${name}[${idx}]: baseline drift maxY=${fMaxY}`);
    }
  });
  return { name, frameCount: strip.frames.length, bounds: { minX, minY, width: maxX - minX + 1, height: maxY - minY + 1 }, errors };
}

function savePreview(outPath, rows) {
  const scale = 3;
  const cell = FRAME_SIZE * scale;
  const cols = rows[0].length;
  const w = cols * cell, h = rows.length * cell;
  const rgba = new Uint8Array(w * h * 4);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const dark = ((x >> 3) + (y >> 3)) % 2 === 0;
      const i = (y * w + x) * 4;
      rgba[i] = dark ? 42 : 52; rgba[i + 1] = dark ? 46 : 56; rgba[i + 2] = dark ? 58 : 68; rgba[i + 3] = 255;
    }
  }
  rows.forEach((row, r) => {
    const baseLine = r * cell + (BASELINE_Y + 2) * scale;
    for (let x = 0; x < w; x++) {
      const i = (baseLine * w + x) * 4;
      rgba[i] = 95; rgba[i + 1] = 105; rgba[i + 2] = 122; rgba[i + 3] = 255;
    }
    row.forEach((frame, c) => {
      const img = frame.upscale(EXPORT_SCALE);
      const ox = c * cell, oy = r * cell;
      for (let y = 0; y < FRAME_SIZE; y++) {
        for (let x = 0; x < FRAME_SIZE; x++) {
          const si = (y * FRAME_SIZE + x) * 4;
          const sa = img.data[si + 3];
          if (sa === 0) continue;
          const alpha = sa / 255;
          for (let sy = 0; sy < scale; sy++) {
            for (let sx = 0; sx < scale; sx++) {
              const di = ((oy + y * scale + sy) * w + (ox + x * scale + sx)) * 4;
              rgba[di] = Math.round(img.data[si] * alpha + rgba[di] * (1 - alpha));
              rgba[di + 1] = Math.round(img.data[si + 1] * alpha + rgba[di + 1] * (1 - alpha));
              rgba[di + 2] = Math.round(img.data[si + 2] * alpha + rgba[di + 2] * (1 - alpha));
              rgba[di + 3] = 255;
            }
          }
        }
      }
    });
  });
  writePng(outPath, w, h, rgba);
}

const CHARACTERS = [
  { id: "astronaut", pal: ASTRO_PAL, anims: buildStandardAnimations(drawAstronaut) },
  { id: "alien", pal: ALIEN_PAL, anims: buildStandardAnimations(drawAlien) },
  { id: "ufo", pal: UFO_PAL, anims: buildStandardAnimations(drawUfo) },
  { id: "star", pal: STAR_PAL, anims: buildStandardAnimations(drawStar) },
  { id: "saturn", pal: SATURN_PAL, anims: buildStandardAnimations(drawSaturn) },
  { id: "moon", pal: MOON_PAL, anims: buildStandardAnimations(drawMoon) },
];

const reports = [];
const previewRows = [];

for (const ch of CHARACTERS) {
  const dir = path.join(ASSETS_BASE, ch.id);
  const masterUp = ch.anims.master.upscale(EXPORT_SCALE);
  writePng(path.join(dir, "master", `${ch.id}-master.png`), FRAME_SIZE, FRAME_SIZE, masterUp.data);

  for (const [animName, grounded] of [
    ["idle", true], ["walk", true], ["sit", true], ["sleep", true],
    ["jump", false], ["happy", false], ["drag", false], ["fall", false],
  ]) {
    const strip = packHorizontalStrip(ch.anims[animName]);
    writePng(path.join(dir, animName, `${animName}-sheet.png`), strip.width, strip.height, strip.data);
    reports.push(validateStrip(`space/${ch.id}/${animName}`, strip, ch.pal, { expectGrounded: grounded }));
  }

  const zzzStrip = packHorizontalStrip(ch.anims.zzz);
  writePng(path.join(dir, "sleep", "zzz-overlay.png"), zzzStrip.width, zzzStrip.height, zzzStrip.data);
  reports.push(validateStrip(`space/${ch.id}/zzz`, zzzStrip, ch.pal, { expectGrounded: false }));

  const sleepCombo = new ArtGrid();
  sleepCombo.data.set(ch.anims.sleep[0].data);
  for (let i = 0; i < sleepCombo.data.length; i += 4) {
    if (ch.anims.zzz[1].data[i + 3] > 0) {
      sleepCombo.data[i] = ch.anims.zzz[1].data[i];
      sleepCombo.data[i + 1] = ch.anims.zzz[1].data[i + 1];
      sleepCombo.data[i + 2] = ch.anims.zzz[1].data[i + 2];
      sleepCombo.data[i + 3] = ch.anims.zzz[1].data[i + 3];
    }
  }
  previewRows.push([
    ch.anims.master, ch.anims.walk[0], ch.anims.walk[2], ch.anims.sit[2],
    sleepCombo, ch.anims.jump[2], ch.anims.happy[1], ch.anims.drag[0],
  ]);
}

const failures = reports.filter((r) => r.errors.length > 0);
if (failures.length > 0) {
  console.error("Space Pack sprite validation FAILED:");
  for (const f of failures) console.error(f.name, f.errors.slice(0, 5));
  process.exit(1);
}

console.log("=== Space Pack (Astronaut, Alien, UFO, Star, Saturn, Moon) Validation PASSED ===");
for (const r of reports.filter((x) => x.name.endsWith("/idle") || x.name.endsWith("/walk"))) {
  console.log(`${r.name.padEnd(28)} | frames=${r.frameCount} | bounds=(${r.bounds.minX},${r.bounds.minY},${r.bounds.width}x${r.bounds.height})`);
}
if (PREVIEW_OUT) {
  savePreview(PREVIEW_OUT, previewRows);
  console.log(`Saved Space Pack preview: ${PREVIEW_OUT}`);
}
