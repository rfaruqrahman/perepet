import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const PROJECT_ROOT = path.resolve(__dirname, "..");
const ASSETS_BASE = path.join(PROJECT_ROOT, "src", "assets", "element");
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

const EMBER_PAL = {
  ...SHARED,
  RED: "#E8452C",     // Outer dancing flame red
  OR: "#F7872E",      // Mid warm campfire orange
  CORE: "#FFE55C",    // Glowing sunny-yellow inner core
  COAL: "#54413B",    // Cozy charcoal stubby feet
};

const DROPLET_PAL = {
  ...SHARED,
  WATER: "#52B8F2",   // Crystal spring water blue
  WATER_HI: "#AEE6FF",// Glossy liquid shine
  WATER_DK: "#2F80C4",// Deep ocean drop shade
  FOAM: "#E8FAFF",    // Splash foam collar
};

const SPROUT_PAL = {
  ...SHARED,
  SEED: "#D99F66",    // Cozy plump woodland acorn/seed body
  SEED_HI: "#F2C591", // Highlight
  SEED_DK: "#A36B3B", // Shade
  LEAF: "#5EC44D",    // Fresh spring twin sprout leaves
  LEAF_HI: "#9DF07A", // Leaf highlight
  LEAF_DK: "#368A34", // Leaf collar & shade
};

const SPARK_PAL = {
  ...SHARED,
  BOLT: "#FFD83D",    // Electric golden lightning body
  BOLT_HI: "#FFF399", // Bright flash highlight
  BOLT_DK: "#D9961A", // Deep amber shade
  ZAP: "#63E6FF",     // Crackling neon-cyan plasma sparks!
};

const FROST_PAL = {
  ...SHARED,
  ICE: "#9EE6FA",     // Faceted glacier ice crystal
  ICE_HI: "#E6FAFF",  // Shimmering snow-crystal highlight
  ICE_DK: "#5BAFD4",  // Crystal shadow facet
  SCARF: "#F06070",   // Cozy crimson winter ribbon!
};

const NIMBUS_PAL = {
  ...SHARED,
  CLOUD: "#FFFBF5",   // Fluffy billowing cloud puff
  CLOUD_HI: "#FFFFFF",// Bright sun-kissed puff
  CLOUD_DK: "#C5DDF2",// Soft sky-blue cloud shadow
  SUN: "#FFD447",     // Tiny peeking golden sunbeam halo!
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
// 1. EMBER — Cute campfire teardrop flame spirit with glowing yellow core & coal feet!
// ============================================================================
function drawEmber(opts = {}) {
  const {
    facing = "front", dy = 0, sit = false, sleep = false,
    eye = "open", mouth = "normal", legs = "stand", phase = 0,
    sparkle = false, showShadow = true,
  } = opts;
  const g = new ArtGrid();
  const P = EMBER_PAL;

  if (sleep) {
    const by = 21 + dy;
    const sh = 30 - by;
    g.roundedRect(9, by, 14, sh, P.RED);
    g.roundedRect(11, by + 2, 10, sh - 3, P.OR);
    g.rect(13, by + 4, 6, 3, P.CORE);
    g.rect(14, by - 2, 4, 2, P.OR);
    g.rect(12, by + 4, 2, 1, P.INK); g.rect(18, by + 4, 2, 1, P.INK);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 8);
    return g;
  }

  const by = (sit ? 15 : 14) + dy;
  const fy = dy < 0 ? 27 + dy : 27;
  const flick = phase % 2 === 0 ? 0 : 1;

  // Dancing tapered flame silhouette!
  g.rect(14 + flick, by - 5, 3, 3, P.RED);
  g.rect(12, by - 3, 8, 4, P.RED);
  g.rect(9, by - 1, 3, 4, P.RED);  // Left wisp tongue
  g.rect(20, by - 1, 3, 4, P.RED); // Right wisp tongue
  const bh = Math.min(13, 29 - by);
  g.roundedRect(8, by + 1, 16, bh, P.RED);
  // Warm orange inner mantle
  g.roundedRect(10, by + 2, 12, Math.max(8, bh - 2), P.OR);
  g.rect(13, by - 1, 6, 4, P.OR);
  // Glowing golden-yellow face core!
  g.roundedRect(11, by + 4, 10, Math.max(5, bh - 5), P.CORE);

  if (facing === "side") {
    g.rect(18, by + 5, 2, 2, P.INK); g.px(18, by + 5, P.WHITE);
    g.px(17, by + 8, P.RED);
    if (legs === "walkA") {
      g.rect(11, fy, 3, 3, P.COAL);
      g.rect(18, fy - 1, 3, 3, P.COAL);
    } else if (legs === "walkB") {
      g.rect(13, fy - 1, 3, 3, P.COAL);
      g.rect(16, fy, 3, 3, P.COAL);
    } else {
      g.rect(11, fy, 3, 3, P.COAL);
      g.rect(18, fy, 3, 3, P.COAL);
    }
  } else {
    drawShinyEyes(g, 11, 19, by + 5, eye);
    g.px(10, by + 8, P.RED); g.px(21, by + 8, P.RED);
    if (mouth === "happy") {
      g.rect(14, by + 8, 4, 2, P.RED);
      g.rect(14, by + 8, 4, 1, P.INK);
    } else if (mouth === "surprised") {
      g.rect(15, by + 8, 2, 2, P.INK);
    } else {
      g.px(14, by + 8, P.INK); g.px(15, by + 9, P.INK); g.px(16, by + 9, P.INK); g.px(17, by + 8, P.INK);
    }
    if (sit) {
      g.rect(10, 28, 4, 2, P.COAL);
      g.rect(18, 28, 4, 2, P.COAL);
    } else if (legs === "flailA" || legs === "flailB") {
      const f = legs === "flailA" ? 0 : 1;
      g.rect(11, fy + f, 3, 2, P.COAL);
      g.rect(18, fy + 1 - f, 3, 2, P.COAL);
    } else {
      g.rect(11, fy, 3, 3, P.COAL);
      g.rect(18, fy, 3, 3, P.COAL);
    }
  }

  g.outline(P.OUTLINE);
  if (sparkle) drawSparkles(g, by - 5);
  if (showShadow) g.shadow(16, ART_BASELINE_Y, 7);
  return g;
}

// ============================================================================
// 2. DROPLET — Plump crystal-cyan water drop spirit with glossy highlight & splash rim!
// ============================================================================
function drawDroplet(opts = {}) {
  const {
    facing = "front", dy = 0, sit = false, sleep = false,
    eye = "open", mouth = "normal", legs = "stand",
    sparkle = false, showShadow = true,
  } = opts;
  const g = new ArtGrid();
  const P = DROPLET_PAL;

  if (sleep) {
    const by = 22 + dy;
    const sh = 30 - by;
    // Melted cozy puddle droplet napping!
    g.roundedRect(7, by, 18, sh, P.WATER);
    g.rect(9, by + 1, 6, 2, P.WATER_HI);
    g.rect(8, by + sh - 2, 16, 2, P.WATER_DK);
    g.rect(12, by + 4, 2, 1, P.INK); g.rect(18, by + 4, 2, 1, P.INK);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 9);
    return g;
  }

  const by = (sit ? 15 : 14) + dy;
  const bh = Math.min(16, 30 - by);

  // Classic crisp teardrop silhouette!
  g.rect(15, by - 5, 2, 3, P.WATER);
  g.rect(13, by - 3, 6, 3, P.WATER);
  g.rect(11, by - 1, 10, 3, P.WATER);
  g.roundedRect(8, by + 1, 16, bh - 1, P.WATER);
  // Glossy translucent water highlight crescent!
  g.rect(11, by + 2, 3, 4, P.WATER_HI); g.px(12, by + 1, P.FOAM);
  g.px(11, by + 6, P.WATER_HI);
  // Deep water shade & white splash foam skirt at bottom!
  g.rect(9, by + bh - 3, 14, 3, P.WATER_DK);
  const splashShift = legs === "walkA" ? 1 : 0;
  g.rect(7 + splashShift, by + bh - 2, 3, 2, P.FOAM);
  g.rect(22 - splashShift, by + bh - 2, 3, 2, P.FOAM);

  if (facing === "side") {
    g.rect(19, by + 6, 2, 2, P.INK); g.px(19, by + 6, P.WHITE);
    g.px(18, by + 9, P.BLUSH);
    g.rect(20, by + 9, 2, 1, P.INK);
  } else {
    drawShinyEyes(g, 11, 19, by + 6, eye);
    g.px(10, by + 9, P.BLUSH); g.px(21, by + 9, P.BLUSH);
    if (mouth === "happy") {
      g.rect(14, by + 9, 4, 2, P.FOAM);
      g.rect(14, by + 9, 4, 1, P.INK);
    } else if (mouth === "surprised") {
      g.rect(15, by + 9, 2, 2, P.INK);
    } else {
      g.rect(15, by + 9, 2, 1, P.INK);
    }
  }

  g.outline(P.OUTLINE);
  if (sparkle) drawSparkles(g, by - 5);
  if (showShadow) g.shadow(16, ART_BASELINE_Y, 8);
  return g;
}

// ============================================================================
// 3. SPROUT — Cozy plump woodland seed/acorn spirit with tall twin spring leaves!
// ============================================================================
function drawSprout(opts = {}) {
  const {
    facing = "front", dy = 0, sit = false, sleep = false,
    eye = "open", mouth = "normal", legs = "stand",
    sparkle = false, showShadow = true,
  } = opts;
  const g = new ArtGrid();
  const P = SPROUT_PAL;

  if (sleep) {
    const by = 21 + dy;
    const sh = 30 - by;
    g.rect(15, by - 3, 2, 3, P.LEAF_DK);
    g.roundedRect(10, by - 4, 5, 3, P.LEAF); g.roundedRect(17, by - 4, 5, 3, P.LEAF);
    g.roundedRect(9, by, 14, sh, P.SEED);
    g.rect(10, by + sh - 2, 12, 2, P.SEED_DK);
    g.rect(12, by + 4, 2, 1, P.INK); g.rect(18, by + 4, 2, 1, P.INK);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 8);
    return g;
  }

  const by = (sit ? 16 : 15) + dy;
  const fy = dy < 0 ? 27 + dy : 27;

  // 1. Iconic tall fresh TWIN-LEAF SPROUT on top of head!
  g.rect(15, by - 4, 2, 4, P.LEAF_DK);
  g.roundedRect(9, by - 6, 6, 4, P.LEAF);  g.rect(10, by - 5, 3, 1, P.LEAF_HI);
  g.roundedRect(17, by - 6, 6, 4, P.LEAF); g.rect(19, by - 5, 3, 1, P.LEAF_HI);

  // 2. Plump round warm-seed body + cute mossy-green leafy cap/collar!
  const bh = Math.min(12, 29 - by);
  g.roundedRect(9, by, 14, bh, P.SEED);
  g.rect(10, by, 12, 3, P.LEAF_DK); // Little mossy acorn cap!
  g.rect(11, by + 3, 8, 2, P.SEED_HI);
  g.rect(10, by + bh - 2, 12, 2, P.SEED_DK);

  if (facing === "side") {
    g.rect(19, by + 5, 2, 2, P.INK); g.px(19, by + 5, P.WHITE);
    g.px(18, by + 8, P.BLUSH);
    if (legs === "walkA") {
      g.rect(11, fy, 3, 3, P.LEAF_DK);
      g.rect(18, fy - 1, 3, 3, P.LEAF);
    } else if (legs === "walkB") {
      g.rect(13, fy - 1, 3, 3, P.LEAF);
      g.rect(16, fy, 3, 3, P.LEAF_DK);
    } else {
      g.rect(11, fy, 3, 3, P.LEAF);
      g.rect(18, fy, 3, 3, P.LEAF);
    }
  } else {
    drawShinyEyes(g, 11, 19, by + 5, eye);
    g.px(10, by + 8, P.BLUSH); g.px(21, by + 8, P.BLUSH);
    if (mouth === "happy") {
      g.rect(14, by + 8, 4, 2, P.BLUSH);
      g.rect(14, by + 8, 4, 1, P.INK);
    } else if (mouth === "surprised") {
      g.rect(15, by + 8, 2, 2, P.INK);
    } else {
      g.rect(14, by + 8, 4, 1, P.INK);
    }
    if (sit) {
      g.rect(10, 28, 4, 2, P.LEAF_DK);
      g.rect(18, 28, 4, 2, P.LEAF_DK);
    } else if (legs === "flailA" || legs === "flailB") {
      const f = legs === "flailA" ? 0 : 1;
      g.rect(11, fy + f, 3, 2, P.LEAF);
      g.rect(18, fy + 1 - f, 3, 2, P.LEAF);
    } else {
      g.rect(11, fy, 3, 3, P.LEAF);
      g.rect(18, fy, 3, 3, P.LEAF);
    }
  }

  g.outline(P.OUTLINE);
  if (sparkle) drawSparkles(g, by - 6);
  if (showShadow) g.shadow(16, ART_BASELINE_Y, 7);
  return g;
}

// ============================================================================
// 4. SPARK — Golden lightning-crystal volt spirit with crackling cyan plasma bolts!
// ============================================================================
function drawSpark(opts = {}) {
  const {
    facing = "front", dy = 0, sit = false, sleep = false,
    eye = "open", mouth = "normal", legs = "stand", phase = 0,
    sparkle = false, showShadow = true,
  } = opts;
  const g = new ArtGrid();
  const P = SPARK_PAL;

  if (sleep) {
    const by = 21 + dy;
    const sh = 30 - by;
    g.roundedRect(9, by, 14, sh, P.BOLT);
    g.rect(11, by + 1, 8, 2, P.BOLT_HI);
    g.rect(10, by + sh - 2, 12, 2, P.BOLT_DK);
    g.rect(12, by + 4, 2, 1, P.INK); g.rect(18, by + 4, 2, 1, P.INK);
    g.px(7, by + 3, P.ZAP); g.px(24, by + 3, P.ZAP);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 8);
    return g;
  }

  const by = (sit ? 15 : 14) + dy;
  const fy = dy < 0 ? 27 + dy : 27;

  // Spiky geometric lightning-diamond volt spirit silhouette! (100% distinct from any animal!)
  g.rect(15, by - 5, 2, 3, P.BOLT);
  g.rect(13, by - 3, 6, 3, P.BOLT);
  // Side crackling lightning wings!
  g.rect(6, by + 3, 4, 4, P.BOLT);  g.rect(5, by + 2, 2, 2, P.ZAP);
  g.rect(22, by + 3, 4, 4, P.BOLT); g.rect(25, by + 2, 2, 2, P.ZAP);
  if (phase % 2 === 0) {
    g.px(7, by - 1, P.ZAP); g.px(24, by + 9, P.ZAP);
  } else {
    g.px(24, by - 1, P.ZAP); g.px(7, by + 9, P.ZAP);
  }

  const bh = Math.min(13, 29 - by);
  g.roundedRect(9, by, 14, bh, P.BOLT);
  g.rect(11, by + 1, 8, 2, P.BOLT_HI);
  g.rect(10, by + bh - 2, 12, 2, P.BOLT_DK);

  if (facing === "side") {
    g.rect(19, by + 4, 2, 2, P.INK); g.px(19, by + 4, P.WHITE);
    g.px(18, by + 7, P.ZAP);
    if (legs === "walkA") {
      g.rect(11, fy, 3, 3, P.BOLT_DK);
      g.rect(18, fy - 1, 3, 3, P.BOLT);
    } else if (legs === "walkB") {
      g.rect(13, fy - 1, 3, 3, P.BOLT);
      g.rect(16, fy, 3, 3, P.BOLT_DK);
    } else {
      g.rect(11, fy, 3, 3, P.BOLT);
      g.rect(18, fy, 3, 3, P.BOLT);
    }
  } else {
    drawShinyEyes(g, 11, 19, by + 4, eye);
    g.px(10, by + 7, P.ZAP); g.px(21, by + 7, P.ZAP); // Glowing cyan plasma cheeks!
    if (mouth === "happy") {
      g.rect(14, by + 7, 4, 2, P.ZAP);
      g.rect(14, by + 7, 4, 1, P.INK);
    } else if (mouth === "surprised") {
      g.rect(15, by + 7, 2, 2, P.INK);
    } else {
      // Mischievous zigzag grin!
      g.px(13, by + 7, P.INK); g.px(14, by + 8, P.INK); g.px(15, by + 7, P.INK);
      g.px(16, by + 8, P.INK); g.px(17, by + 7, P.INK); g.px(18, by + 8, P.INK);
    }
    if (sit) {
      g.rect(10, 28, 4, 2, P.BOLT_DK);
      g.rect(18, 28, 4, 2, P.BOLT_DK);
    } else if (legs === "flailA" || legs === "flailB") {
      const f = legs === "flailA" ? 0 : 1;
      g.rect(11, fy + f, 3, 2, P.BOLT);
      g.rect(18, fy + 1 - f, 3, 2, P.BOLT);
    } else {
      g.rect(11, fy, 3, 3, P.BOLT);
      g.rect(18, fy, 3, 3, P.BOLT);
    }
  }

  g.outline(P.OUTLINE);
  if (sparkle) drawSparkles(g, by - 5);
  if (showShadow) g.shadow(16, ART_BASELINE_Y, 7);
  return g;
}

// ============================================================================
// 5. FROST — Faceted glacier ice-cube crystal spirit with snowy cap & red winter scarf!
// ============================================================================
function drawFrost(opts = {}) {
  const {
    facing = "front", dy = 0, sit = false, sleep = false,
    eye = "open", mouth = "normal", legs = "stand",
    sparkle = false, showShadow = true,
  } = opts;
  const g = new ArtGrid();
  const P = FROST_PAL;

  if (sleep) {
    const by = 21 + dy;
    const sh = 30 - by;
    g.roundedRect(9, by, 14, sh, P.ICE);
    g.rect(10, by, 12, 3, P.ICE_HI);
    g.rect(9, by + sh - 3, 14, 2, P.SCARF);
    g.rect(12, by + 4, 2, 1, P.INK); g.rect(18, by + 4, 2, 1, P.INK);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 8);
    return g;
  }

  const by = (sit ? 15 : 14) + dy;
  const fy = dy < 0 ? 27 + dy : 27;

  // Crystal crown ice-spikes on top!
  g.rect(11, by - 3, 2, 3, P.ICE_HI);
  g.rect(15, by - 5, 2, 5, P.ICE_HI);
  g.rect(19, by - 3, 2, 3, P.ICE_HI);

  // Crisp faceted ice-cube crystal body!
  const bh = Math.min(13, 29 - by);
  g.roundedRect(9, by, 14, bh, P.ICE);
  g.rect(10, by + 1, 5, 6, P.ICE_HI); // Diagonal crystal glass glint!
  g.rect(18, by + 1, 4, bh - 2, P.ICE_DK);
  // Cozy bright red winter scarf around its frosty waist!
  g.rect(9, by + bh - 4, 14, 2, P.SCARF);
  g.rect(19, by + bh - 2, 3, 3, P.SCARF); // Dangling scarf tail!

  if (facing === "side") {
    g.rect(19, by + 4, 2, 2, P.INK); g.px(19, by + 4, P.WHITE);
    g.px(18, by + 7, P.BLUSH);
    if (legs === "walkA") {
      g.rect(11, fy, 3, 3, P.ICE_DK);
      g.rect(18, fy - 1, 3, 3, P.ICE);
    } else if (legs === "walkB") {
      g.rect(13, fy - 1, 3, 3, P.ICE);
      g.rect(16, fy, 3, 3, P.ICE_DK);
    } else {
      g.rect(11, fy, 3, 3, P.ICE);
      g.rect(18, fy, 3, 3, P.ICE);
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
      g.rect(15, by + 7, 2, 1, P.INK);
    }
    if (sit) {
      g.rect(10, 28, 4, 2, P.ICE_DK);
      g.rect(18, 28, 4, 2, P.ICE_DK);
    } else if (legs === "flailA" || legs === "flailB") {
      const f = legs === "flailA" ? 0 : 1;
      g.rect(11, fy + f, 3, 2, P.ICE);
      g.rect(18, fy + 1 - f, 3, 2, P.ICE);
    } else {
      g.rect(11, fy, 3, 3, P.ICE);
      g.rect(18, fy, 3, 3, P.ICE);
    }
  }

  g.outline(P.OUTLINE);
  if (sparkle) drawSparkles(g, by - 5);
  if (showShadow) g.shadow(16, ART_BASELINE_Y, 7);
  return g;
}

// ============================================================================
// 6. NIMBUS — Fluffy cotton cloud spirit with soft sky shadow & peeking sun!
// ============================================================================
function drawNimbus(opts = {}) {
  const {
    facing = "front", dy = 0, sit = false, sleep = false,
    eye = "open", mouth = "normal", legs = "stand",
    sparkle = false, showShadow = true,
  } = opts;
  const g = new ArtGrid();
  const P = NIMBUS_PAL;

  if (sleep) {
    const by = 21 + dy;
    const sh = 30 - by;
    g.roundedRect(6, by + 1, 20, sh - 1, P.CLOUD);
    g.roundedRect(10, by - 2, 12, 5, P.CLOUD_HI);
    g.rect(7, by + sh - 2, 18, 2, P.CLOUD_DK);
    g.rect(12, by + 4, 2, 1, P.INK); g.rect(18, by + 4, 2, 1, P.INK);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 9);
    return g;
  }

  const by = (sit ? 16 : 15) + dy;
  const bh = Math.min(12, 29 - by);

  // Tiny cheerful golden sun peeking over upper-right cloud puff!
  g.roundedRect(19, by - 5, 5, 5, P.SUN);
  g.px(21, by - 6, P.SUN); g.px(25, by - 3, P.SUN);

  // Billowing triple-puff cloud silhouette!
  g.roundedRect(11, by - 3, 10, 6, P.CLOUD);
  g.roundedRect(6, by + 1, 7, 8, P.CLOUD);
  g.roundedRect(19, by + 1, 7, 8, P.CLOUD);
  g.roundedRect(8, by, 16, bh, P.CLOUD);
  g.rect(12, by - 2, 8, 2, P.CLOUD_HI);
  g.rect(7, by + bh - 2, 18, 2, P.CLOUD_DK);

  // Tiny bouncy puffy feet!
  const fy = dy < 0 ? 27 + dy : 27;
  if (facing === "side") {
    g.rect(19, by + 4, 2, 2, P.INK); g.px(19, by + 4, P.WHITE);
    g.px(18, by + 7, P.BLUSH);
    const s = legs === "walkA" ? 0 : 1;
    g.rect(11 + s, fy, 3, 3, P.CLOUD_DK);
    g.rect(18 - s, fy, 3, 3, P.CLOUD);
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
    if (sit) {
      g.rect(10, 28, 4, 2, P.CLOUD_DK);
      g.rect(18, 28, 4, 2, P.CLOUD_DK);
    } else if (legs === "flailA" || legs === "flailB") {
      const f = legs === "flailA" ? 0 : 1;
      g.rect(11, fy + f, 3, 2, P.CLOUD_DK);
      g.rect(18, fy + 1 - f, 3, 2, P.CLOUD_DK);
    } else {
      g.rect(11, fy, 3, 3, P.CLOUD_DK);
      g.rect(18, fy, 3, 3, P.CLOUD_DK);
    }
  }

  g.outline(P.OUTLINE);
  if (sparkle) drawSparkles(g, by - 5);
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
      drawFn({ facing: "front", dy: -2, phase: 1, showShadow: false }),
      drawFn({ facing: "front", dy: -3, eye: "happy", mouth: "happy", phase: 0, showShadow: false }),
      drawFn({ facing: "front", dy: -2, phase: 1, showShadow: false }),
      drawFn({ facing: "front", dy: 1, eye: "happy", phase: 0 }),
      drawFn({ facing: "front", dy: 0, phase: 1 }),
    ],
    happy: [
      drawFn({ facing: "front", dy: 0, eye: "happy", mouth: "happy", phase: 0 }),
      drawFn({ facing: "front", dy: -2, eye: "happy", mouth: "happy", phase: 1, sparkle: true, showShadow: false }),
      drawFn({ facing: "front", dy: 0, eye: "happy", mouth: "happy", phase: 0, sparkle: true }),
      drawFn({ facing: "front", dy: -2, eye: "happy", mouth: "happy", phase: 1, sparkle: true, showShadow: false }),
      drawFn({ facing: "front", dy: 0, eye: "happy", mouth: "happy", phase: 0 }),
      drawFn({ facing: "front", dy: 0, phase: 1 }),
    ],
    drag: [
      drawFn({ facing: "front", dy: -1, eye: "wide", mouth: "surprised", legs: "flailA", phase: 0, showShadow: false }),
      drawFn({ facing: "front", dy: -1, eye: "wide", mouth: "surprised", legs: "flailB", phase: 1, showShadow: false }),
      drawFn({ facing: "front", dy: -1, eye: "wide", mouth: "surprised", legs: "flailA", phase: 0, showShadow: false }),
      drawFn({ facing: "front", dy: -1, eye: "wide", mouth: "surprised", legs: "flailB", phase: 1, showShadow: false }),
    ],
    fall: [
      drawFn({ facing: "front", dy: -1, eye: "wide", mouth: "surprised", legs: "flailA", phase: 0, showShadow: false }),
      drawFn({ facing: "front", dy: -1, eye: "wide", mouth: "surprised", legs: "flailB", phase: 1, showShadow: false }),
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
  { id: "ember", pal: EMBER_PAL, anims: buildStandardAnimations(drawEmber) },
  { id: "droplet", pal: DROPLET_PAL, anims: buildStandardAnimations(drawDroplet) },
  { id: "sprout", pal: SPROUT_PAL, anims: buildStandardAnimations(drawSprout) },
  { id: "spark", pal: SPARK_PAL, anims: buildStandardAnimations(drawSpark) },
  { id: "frost", pal: FROST_PAL, anims: buildStandardAnimations(drawFrost) },
  { id: "nimbus", pal: NIMBUS_PAL, anims: buildStandardAnimations(drawNimbus) },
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
    reports.push(validateStrip(`element/${ch.id}/${animName}`, strip, ch.pal, { expectGrounded: grounded }));
  }

  const zzzStrip = packHorizontalStrip(ch.anims.zzz);
  writePng(path.join(dir, "sleep", "zzz-overlay.png"), zzzStrip.width, zzzStrip.height, zzzStrip.data);
  reports.push(validateStrip(`element/${ch.id}/zzz`, zzzStrip, ch.pal, { expectGrounded: false }));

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
  console.error("Element Pack sprite validation FAILED:");
  for (const f of failures) console.error(f.name, f.errors.slice(0, 5));
  process.exit(1);
}

console.log("=== Element Pack (Ember, Droplet, Sprout, Spark, Frost, Nimbus) Validation PASSED ===");
for (const r of reports.filter((x) => x.name.endsWith("/idle") || x.name.endsWith("/walk"))) {
  console.log(`${r.name.padEnd(28)} | frames=${r.frameCount} | bounds=(${r.bounds.minX},${r.bounds.minY},${r.bounds.width}x${r.bounds.height})`);
}
if (PREVIEW_OUT) {
  savePreview(PREVIEW_OUT, previewRows);
  console.log(`Saved Element Pack preview: ${PREVIEW_OUT}`);
}
