import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const PROJECT_ROOT = path.resolve(__dirname, "..");
const ASSETS_BASE = path.join(PROJECT_ROOT, "src", "assets", "cozy");
const PREVIEW_OUT = process.argv[2] || null;

// Exact shared chunky retro pixel spec across ALL Perepet packs (32x32 -> 64x64, baseline row 61)
const ART_SIZE = 32;
const EXPORT_SCALE = 2;
const FRAME_SIZE = ART_SIZE * EXPORT_SCALE;
const ART_BASELINE_Y = 30;
const BASELINE_Y = ART_BASELINE_Y * EXPORT_SCALE;

const SHARED = {
  OUTLINE: "#3B2314",
  INK: "#23130C",
  BLUSH: "#EA947F",
  SPARKLE: "#FFE57F",
  ZZZ_FILL: "#FFF6E5",
  SHADOW: "#23130C",
};

const CAPYBARA_PAL = {
  ...SHARED,
  FUR: "#B68255",
  FUR_DARK: "#8A5C38",
  SNOUT: "#D8AC82",
  EAR_DARK: "#6B452A",
  YUZU: "#F59B38",
  YUZU_HI: "#FFD06B",
  LEAF: "#62B85A",
};

const FROG_PAL = {
  ...SHARED,
  GREEN: "#68C458",
  GREEN_DARK: "#43913B",
  GREEN_HI: "#9BE37F",
  BELLY: "#F7EBB9",
  WHITE: "#FFF9EE",
};

const DUCK_PAL = {
  ...SHARED,
  YELLOW: "#FFD756",
  YELLOW_DARK: "#E0A534",
  YELLOW_HI: "#FFF0A6",
  ORANGE: "#F27E35",
  ORANGE_DARK: "#C75A20",
};

const SHIBA_PAL = {
  ...SHARED,
  FUR: "#DF8F45",
  FUR_DARK: "#B46628",
  CREAM: "#FFF4DE",
  CREAM_DARK: "#E3CFAF",
};

const AXOLOTL_PAL = {
  ...SHARED,
  PINK: "#FBB6C8",
  PINK_DARK: "#DD87A1",
  BELLY: "#FFE3EC",
  GILL: "#EB5D7E",
  GILL_DARK: "#C23D5E",
};

const PENGUIN_PAL = {
  ...SHARED,
  NAVY: "#3E4C66",
  NAVY_DARK: "#273145",
  NAVY_HI: "#5A6C8C",
  WHITE: "#FFF9F0",
  WHITE_SHADE: "#DCDDE6",
  BEAK: "#F59A38",
  BEAK_DARK: "#C96E20",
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
    const ix = Math.round(x);
    const iy = Math.round(y);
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
  blit(src, dx = 0, dy = 0) {
    for (let y = 0; y < src.height; y++) {
      for (let x = 0; x < src.width; x++) {
        const si = (y * src.width + x) * 4;
        const sa = src.data[si + 3];
        if (sa === 0) continue;
        const tx = dx + x, ty = dy + y;
        if (!this.inBounds(tx, ty)) continue;
        const di = (ty * this.width + tx) * 4;
        if (sa === 255 || this.data[di + 3] === 0) {
          this.data[di] = src.data[si]; this.data[di + 1] = src.data[si + 1];
          this.data[di + 2] = src.data[si + 2]; this.data[di + 3] = sa;
        }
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

function drawEyePair(g, lx, rx, ey, style, color = SHARED.INK) {
  if (style === "open") {
    g.rect(lx, ey, 1, 2, color);
    g.rect(rx, ey, 1, 2, color);
  } else if (style === "chill") {
    g.rect(lx, ey + 1, 2, 1, color);
    g.rect(rx, ey + 1, 2, 1, color);
  } else if (style === "wide") {
    g.rect(lx, ey, 2, 2, color);
    g.rect(rx, ey, 2, 2, color);
  } else if (style === "blink" || style === "sleep") {
    g.rect(lx, ey + 1, 2, 1, color);
    g.rect(rx, ey + 1, 2, 1, color);
  } else if (style === "happy") {
    g.px(lx, ey + 1, color); g.px(lx + 1, ey, color);
    g.px(rx, ey, color); g.px(rx + 1, ey + 1, color);
  }
}

function drawSparkles(g, y0 = 9) {
  g.px(6, y0 + 2, SHARED.SPARKLE);
  g.px(25, y0, SHARED.SPARKLE);
  g.px(26, y0 + 3, SHARED.SPARKLE);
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
// 1. CAPYBARA — Chill rounded brown capybara with citrus yuzu on head!
// ============================================================================
function drawCapybara(opts = {}) {
  const {
    facing = "front", dy = 0, sit = false, sleep = false,
    eye = "chill", mouth = "normal", legs = "stand",
    sparkle = false, showShadow = true,
  } = opts;
  const g = new ArtGrid();
  const P = CAPYBARA_PAL;

  if (sleep) {
    const by = 21 + dy;
    const sh = 30 - by;
    g.roundedRect(7, by, 18, sh, P.FUR);
    g.rect(8, by + sh - 2, 16, 2, P.FUR_DARK);
    g.roundedRect(19, by + 2, 6, Math.min(5, sh - 2), P.SNOUT);
    g.rect(11, by - 1, 2, 2, P.EAR_DARK);
    g.rect(18, by - 1, 2, 2, P.EAR_DARK);
    // Tiny resting yuzu on head
    g.roundedRect(14, by - 3, 4, 3, P.YUZU);
    g.px(15, by - 3, P.YUZU_HI);
    g.px(16, by - 4, P.LEAF);
    g.rect(15, by + 3, 2, 1, P.INK);
    g.px(23, by + 4, P.INK);
    g.px(19, by + 5, P.BLUSH);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 9);
    return g;
  }

  if (facing === "side") {
    const by = 16 + dy;
    // Barrel body + blocky chill capybara head facing right
    g.roundedRect(8, by + 3, 14, 9, P.FUR);
    g.roundedRect(15, by - 2, 10, 9, P.FUR);
    g.roundedRect(21, by + 1, 5, 5, P.SNOUT);
    g.rect(9, by + 10, 12, 2, P.FUR_DARK);
    // Tiny dark ear
    g.rect(15, by - 4, 2, 3, P.EAR_DARK);
    // Iconic yuzu citrus balanced on head!
    g.roundedRect(18, by - 6, 4, 4, P.YUZU);
    g.px(19, by - 5, P.YUZU_HI);
    g.px(20, by - 7, P.LEAF);
    // Chill flat eye & nose
    g.rect(20, by + 1, 2, 1, P.INK);
    g.px(25, by + 2, P.INK);
    g.px(21, by + 4, P.BLUSH);
    // Stubby walking legs
    if (legs === "walkA") {
      g.rect(10, by + 11, 3, 3, P.FUR_DARK);
      g.rect(18, by + 11, 3, 3, P.FUR);
    } else if (legs === "walkB") {
      g.rect(12, by + 11, 3, 3, P.FUR);
      g.rect(16, by + 11, 3, 3, P.FUR_DARK);
    } else {
      g.rect(10, by + 11, 3, 3, P.FUR);
      g.rect(18, by + 11, 3, 3, P.FUR);
    }
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 7);
    return g;
  }

  const by = (sit ? 16 : 15) + dy;
  const bh = sit ? Math.min(14, 30 - by) : Math.min(13, 29 - by);
  const fy = dy < 0 ? 27 + dy : 27;
  // Chubby capybara head & body
  g.roundedRect(9, by, 14, bh, P.FUR);
  g.rect(10, by + bh - 2, 12, 2, P.FUR_DARK);
  // Small rounded ears
  g.rect(9, by - 2, 3, 3, P.EAR_DARK);
  g.rect(20, by - 2, 3, 3, P.EAR_DARK);
  // Yuzu orange on top of head!
  const yzDy = mouth === "surprised" ? -1 : 0;
  g.roundedRect(14, by - 4 + yzDy, 4, 4, P.YUZU);
  g.px(15, by - 3 + yzDy, P.YUZU_HI);
  g.px(16, by - 5 + yzDy, P.LEAF);
  // Snout + nose
  g.roundedRect(13, by + 4, 6, 4, P.SNOUT);
  g.rect(15, by + 4, 2, 1, P.INK);
  g.px(15, by + 6, P.INK); g.px(16, by + 6, P.INK);
  if (mouth === "happy") g.px(15, by + 7, P.BLUSH);
  // Chill eyes & blush
  drawEyePair(g, 11, 19, by + 3, eye === "open" ? "chill" : eye);
  g.px(10, by + 6, P.BLUSH);
  g.px(21, by + 6, P.BLUSH);
  // Cute little front paws
  if (sit) {
    g.rect(11, 28, 3, 2, P.FUR_DARK);
    g.rect(18, 28, 3, 2, P.FUR_DARK);
  } else if (legs === "flailA" || legs === "flailB") {
    const f = legs === "flailA" ? 0 : 1;
    g.rect(10, fy + f, 3, 2, P.FUR_DARK);
    g.rect(19, fy + 1 - f, 3, 2, P.FUR_DARK);
  } else {
    g.rect(10, fy, 3, 3, P.FUR);
    g.rect(19, fy, 3, 3, P.FUR);
  }
  g.outline(P.OUTLINE);
  if (sparkle) drawSparkles(g, by - 5);
  if (showShadow) g.shadow(16, ART_BASELINE_Y, 6);
  return g;
}

// ============================================================================
// 2. FROG — Chubby cozy green frog with big top eye bumps & cream belly!
// ============================================================================
function drawFrog(opts = {}) {
  const {
    facing = "front", dy = 0, sit = false, sleep = false,
    eye = "open", mouth = "normal", legs = "stand",
    sparkle = false, showShadow = true,
  } = opts;
  const g = new ArtGrid();
  const P = FROG_PAL;

  if (sleep) {
    const by = 22 + dy;
    const sh = 30 - by;
    g.roundedRect(8, by, 16, sh, P.GREEN);
    g.rect(9, by + sh - 2, 14, 2, P.GREEN_DARK);
    g.roundedRect(10, by - 2, 4, 3, P.GREEN);
    g.roundedRect(18, by - 2, 4, 3, P.GREEN);
    g.rect(11, by, 2, 1, P.INK);
    g.rect(19, by, 2, 1, P.INK);
    g.rect(13, by + 3, 6, Math.max(2, sh - 4), P.BELLY);
    g.px(10, by + 3, P.BLUSH); g.px(21, by + 3, P.BLUSH);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 8);
    return g;
  }

  if (facing === "side") {
    const by = 17 + dy;
    g.roundedRect(9, by + 2, 14, 9, P.GREEN);
    g.rect(10, by + 9, 12, 2, P.GREEN_DARK);
    g.rect(17, by + 5, 5, 5, P.BELLY);
    // Top eye bumps
    g.roundedRect(17, by - 2, 4, 4, P.GREEN);
    g.rect(18, by - 1, 2, 2, P.WHITE);
    g.px(19, by - 1, P.INK);
    g.px(21, by + 4, P.BLUSH);
    g.rect(20, by + 3, 3, 1, P.INK);
    // Hopping legs
    if (legs === "walkA") {
      g.rect(9, by + 10, 4, 3, P.GREEN_DARK);
      g.rect(18, by + 10, 4, 3, P.GREEN);
    } else if (legs === "walkB") {
      g.rect(11, by + 10, 4, 3, P.GREEN);
      g.rect(16, by + 10, 4, 3, P.GREEN_DARK);
    } else {
      g.rect(10, by + 10, 4, 3, P.GREEN);
      g.rect(18, by + 10, 4, 3, P.GREEN);
    }
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 7);
    return g;
  }

  const by = (sit ? 18 : 17) + dy;
  const bh = sit ? Math.min(11, 30 - by) : Math.min(11, 29 - by);
  const fy = dy < 0 ? 27 + dy : 27;
  // Plump frog body
  g.roundedRect(8, by, 16, bh, P.GREEN);
  g.rect(10, by + 1, 12, 2, P.GREEN_HI);
  g.rect(9, by + bh - 2, 14, 2, P.GREEN_DARK);
  // Iconic big protruding top frog eyes!
  g.roundedRect(9, by - 4, 5, 5, P.GREEN);
  g.roundedRect(18, by - 4, 5, 5, P.GREEN);
  if (eye === "open" || eye === "wide") {
    g.rect(10, by - 3, 3, 3, P.WHITE);
    g.rect(19, by - 3, 3, 3, P.WHITE);
    g.rect(11, by - 2, 2, 2, P.INK);
    g.rect(19, by - 2, 2, 2, P.INK);
  } else {
    drawEyePair(g, 10, 20, by - 3, eye);
  }
  // Cream belly + rosy cheeks + wide cute frog smile
  g.roundedRect(11, by + 4, 10, Math.min(5, bh - 5), P.BELLY);
  g.px(9, by + 2, P.BLUSH); g.px(22, by + 2, P.BLUSH);
  if (mouth === "happy") {
    g.rect(13, by + 2, 6, 1, P.INK);
    g.rect(14, by + 3, 4, 1, P.BLUSH);
  } else if (mouth === "surprised") {
    g.rect(15, by + 2, 2, 2, P.INK);
  } else {
    g.rect(13, by + 2, 6, 1, P.INK);
  }
  // Splayed cute frog feet
  if (sit) {
    g.rect(7, 28, 4, 2, P.GREEN_DARK);
    g.rect(21, 28, 4, 2, P.GREEN_DARK);
  } else if (legs === "flailA" || legs === "flailB") {
    const f = legs === "flailA" ? 0 : 1;
    g.rect(9, fy + f, 4, 2, P.GREEN);
    g.rect(19, fy + 1 - f, 4, 2, P.GREEN);
  } else {
    g.rect(8, fy, 4, 3, P.GREEN);
    g.rect(20, fy, 4, 3, P.GREEN);
  }
  g.outline(P.OUTLINE);
  if (sparkle) drawSparkles(g, by - 6);
  if (showShadow) g.shadow(16, ART_BASELINE_Y, 7);
  return g;
}

// ============================================================================
// 3. DUCK — Sunny plump chibi duckling with orange bill & flapping wings!
// ============================================================================
function drawDuck(opts = {}) {
  const {
    facing = "front", dy = 0, sit = false, sleep = false,
    eye = "open", mouth = "normal", legs = "stand", arms = "rest",
    sparkle = false, showShadow = true,
  } = opts;
  const g = new ArtGrid();
  const P = DUCK_PAL;

  if (sleep) {
    const by = 21 + dy;
    const sh = 30 - by;
    g.roundedRect(8, by, 16, sh, P.YELLOW);
    g.rect(9, by + sh - 2, 14, 2, P.YELLOW_DARK);
    g.rect(14, by - 2, 2, 2, P.YELLOW);
    g.rect(21, by + 4, 4, 2, P.ORANGE);
    g.rect(16, by + 3, 2, 1, P.INK);
    g.px(19, by + 5, P.BLUSH);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 8);
    return g;
  }

  if (facing === "side") {
    const by = 14 + dy;
    // Head + plump duck tail body
    g.roundedRect(9, by + 6, 13, 8, P.YELLOW);
    g.px(8, by + 6, P.YELLOW); g.px(8, by + 7, P.YELLOW);
    g.roundedRect(13, by, 10, 8, P.YELLOW);
    g.rect(16, by - 2, 2, 2, P.YELLOW);
    g.rect(14, by + 1, 6, 2, P.YELLOW_HI);
    // Wing
    g.roundedRect(12, by + 8, 6, 4, P.YELLOW_DARK);
    // Orange bill sticking right!
    g.rect(22, by + 4, 4, 2, P.ORANGE);
    g.rect(22, by + 5, 3, 1, P.ORANGE_DARK);
    // Eye & blush
    g.rect(19, by + 2, 1, 2, P.INK);
    g.px(18, by + 5, P.BLUSH);
    // Orange webbed feet
    if (legs === "walkA") {
      g.rect(12, by + 13, 3, 3, P.ORANGE);
      g.rect(17, by + 13, 3, 2, P.ORANGE_DARK);
    } else if (legs === "walkB") {
      g.rect(13, by + 13, 3, 2, P.ORANGE_DARK);
      g.rect(16, by + 13, 3, 3, P.ORANGE);
    } else {
      g.rect(12, by + 13, 3, 3, P.ORANGE);
      g.rect(17, by + 13, 3, 3, P.ORANGE);
    }
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 6);
    return g;
  }

  const by = (sit ? 15 : 14) + dy;
  const fy = dy < 0 ? 27 + dy : 27;
  // Plump round duck head + body
  g.roundedRect(10, by, 12, 8, P.YELLOW);
  g.rect(15, by - 2, 2, 2, P.YELLOW);
  g.rect(12, by + 1, 8, 2, P.YELLOW_HI);
  const bodyH = Math.min(7, 29 - (by + 7));
  g.roundedRect(9, by + 7, 14, bodyH, P.YELLOW);
  g.rect(10, by + 7 + bodyH - 2, 12, 2, P.YELLOW_DARK);
  // Little wings on sides
  if (arms === "up") {
    g.rect(7, by + 6, 3, 4, P.YELLOW_DARK);
    g.rect(22, by + 6, 3, 4, P.YELLOW_DARK);
  } else {
    g.rect(8, by + 8, 2, 4, P.YELLOW_DARK);
    g.rect(22, by + 8, 2, 4, P.YELLOW_DARK);
  }
  // Cute orange duck bill + eyes + cheeks
  drawEyePair(g, 12, 19, by + 3, eye);
  g.rect(14, by + 5, 4, 2, P.ORANGE);
  if (mouth === "happy" || mouth === "surprised") {
    g.rect(15, by + 6, 2, 1, P.ORANGE_DARK);
  }
  g.px(11, by + 5, P.BLUSH); g.px(20, by + 5, P.BLUSH);
  // Feet
  if (sit) {
    g.rect(11, 28, 3, 2, P.ORANGE);
    g.rect(18, 28, 3, 2, P.ORANGE);
  } else if (legs === "flailA" || legs === "flailB") {
    const f = legs === "flailA" ? 0 : 1;
    g.rect(11, fy + f, 3, 2, P.ORANGE);
    g.rect(18, fy + 1 - f, 3, 2, P.ORANGE);
  } else {
    g.rect(11, fy, 3, 3, P.ORANGE);
    g.rect(18, fy, 3, 3, P.ORANGE);
  }
  g.outline(P.OUTLINE);
  if (sparkle) drawSparkles(g, by - 4);
  if (showShadow) g.shadow(16, ART_BASELINE_Y, 6);
  return g;
}

// ============================================================================
// 4. SHIBA — Toasted Shiba Inu with cream cheeks, eyebrows & curled tail!
// ============================================================================
function drawShiba(opts = {}) {
  const {
    facing = "front", dy = 0, sit = false, sleep = false,
    eye = "open", mouth = "normal", legs = "stand", arms = "rest",
    sparkle = false, showShadow = true,
  } = opts;
  const g = new ArtGrid();
  const P = SHIBA_PAL;

  if (sleep) {
    const by = 21 + dy;
    const sh = 30 - by;
    g.roundedRect(7, by, 18, sh, P.FUR);
    g.roundedRect(8, by + 4, 15, sh - 4, P.CREAM);
    g.rect(17, by - 2, 2, 2, P.FUR);
    g.rect(22, by - 2, 2, 2, P.FUR);
    g.rect(18, by + 3, 2, 1, P.INK);
    g.px(22, by + 4, P.INK);
    g.roundedRect(6, by + 1, 3, 4, P.FUR_DARK);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 9);
    return g;
  }

  if (facing === "side") {
    const by = 14 + dy;
    // Curled fluffy shiba tail on left
    g.roundedRect(7, by + 5, 4, 5, P.FUR);
    g.px(8, by + 6, P.CREAM);
    // Body + head
    g.roundedRect(10, by + 7, 11, 7, P.FUR);
    g.rect(12, by + 11, 8, 3, P.CREAM);
    g.roundedRect(14, by, 10, 9, P.FUR);
    // Pointed Shiba ears
    g.rect(15, by - 3, 2, 3, P.FUR);
    g.px(16, by - 1, P.CREAM);
    g.rect(20, by - 3, 2, 3, P.FUR_DARK);
    // Cream lower cheek + snout + iconic shiba eyebrow dot!
    g.rect(18, by + 5, 7, 4, P.CREAM);
    g.px(20, by + 2, P.CREAM); // Shiba eyebrow!
    g.rect(20, by + 3, 1, 2, P.INK);
    g.px(24, by + 5, P.INK); // Nose
    g.px(21, by + 6, P.BLUSH);
    // Paws
    if (legs === "walkA") {
      g.rect(11, by + 13, 3, 3, P.CREAM_DARK);
      g.rect(18, by + 13, 3, 3, P.CREAM);
    } else if (legs === "walkB") {
      g.rect(13, by + 13, 3, 3, P.CREAM);
      g.rect(16, by + 13, 3, 3, P.CREAM_DARK);
    } else {
      g.rect(11, by + 13, 3, 3, P.CREAM);
      g.rect(18, by + 13, 3, 3, P.CREAM);
    }
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 6);
    return g;
  }

  const by = (sit ? 15 : 14) + dy;
  const fy = dy < 0 ? 27 + dy : 27;
  // Fluffy curled tail peeking behind right side
  g.roundedRect(21, by + 7, 4, 4, P.FUR);
  g.px(22, by + 8, P.CREAM);
  // Head & body
  g.roundedRect(9, by, 14, 9, P.FUR);
  // Pointy triangular Shiba ears
  g.rect(10, by - 3, 3, 3, P.FUR); g.px(11, by - 1, P.CREAM);
  g.rect(19, by - 3, 3, 3, P.FUR); g.px(20, by - 1, P.CREAM);
  // Iconic cream Shiba face cheeks + belly + eyebrow dots!
  g.rect(10, by + 5, 12, 4, P.CREAM);
  g.rect(13, by + 4, 6, 2, P.CREAM);
  g.px(12, by + 2, P.CREAM); g.px(19, by + 2, P.CREAM); // Eyebrow dots!
  const bodyH = Math.min(6, 29 - (by + 8));
  g.roundedRect(10, by + 8, 12, bodyH, P.FUR);
  g.rect(12, by + 9, 8, Math.max(2, bodyH - 1), P.CREAM);
  // Arms
  if (arms === "up") {
    g.rect(8, by + 6, 2, 4, P.FUR);
    g.rect(22, by + 6, 2, 4, P.FUR);
  }
  // Eyes, nose, happy tongue!
  drawEyePair(g, 12, 19, by + 3, eye);
  g.rect(15, by + 5, 2, 1, P.INK);
  if (mouth === "happy") {
    g.rect(15, by + 6, 2, 2, P.BLUSH);
  } else {
    g.px(14, by + 6, P.INK); g.px(17, by + 6, P.INK);
  }
  g.px(10, by + 6, P.BLUSH); g.px(21, by + 6, P.BLUSH);
  // Paws
  if (sit) {
    g.rect(11, 28, 3, 2, P.CREAM);
    g.rect(18, 28, 3, 2, P.CREAM);
  } else if (legs === "flailA" || legs === "flailB") {
    const f = legs === "flailA" ? 0 : 1;
    g.rect(11, fy + f, 3, 2, P.CREAM);
    g.rect(18, fy + 1 - f, 3, 2, P.CREAM);
  } else {
    g.rect(11, fy, 3, 3, P.CREAM);
    g.rect(18, fy, 3, 3, P.CREAM);
  }
  g.outline(P.OUTLINE);
  if (sparkle) drawSparkles(g, by - 5);
  if (showShadow) g.shadow(16, ART_BASELINE_Y, 6);
  return g;
}

// ============================================================================
// 5. AXOLOTL — Sakura-pink chibi axolotl with 3 coral gill fronds each side!
// ============================================================================
function drawAxolotl(opts = {}) {
  const {
    facing = "front", dy = 0, sit = false, sleep = false,
    eye = "open", mouth = "normal", legs = "stand",
    sparkle = false, showShadow = true,
  } = opts;
  const g = new ArtGrid();
  const P = AXOLOTL_PAL;

  if (sleep) {
    const by = 21 + dy;
    const sh = 30 - by;
    g.roundedRect(8, by, 16, sh, P.PINK);
    g.rect(10, by + sh - 3, 12, 3, P.BELLY);
    // Gill fronds resting
    g.rect(6, by + 1, 2, 1, P.GILL); g.rect(6, by + 3, 2, 1, P.GILL); g.rect(6, by + 5, 2, 1, P.GILL);
    g.rect(24, by + 1, 2, 1, P.GILL); g.rect(24, by + 3, 2, 1, P.GILL); g.rect(24, by + 5, 2, 1, P.GILL);
    drawEyePair(g, 12, 18, by + 3, "sleep");
    g.px(11, by + 5, P.BLUSH); g.px(20, by + 5, P.BLUSH);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 8);
    return g;
  }

  if (facing === "side") {
    const by = 15 + dy;
    // Cute finned tail on left
    g.roundedRect(6, by + 8, 6, 4, P.PINK_DARK);
    g.rect(7, by + 7, 4, 1, P.GILL);
    // Body + rounded head
    g.roundedRect(10, by + 6, 11, 7, P.PINK);
    g.rect(12, by + 10, 8, 3, P.BELLY);
    g.roundedRect(14, by, 10, 8, P.PINK);
    // Iconic 3 coral gill fronds behind cheek!
    g.rect(11, by + 1, 3, 1, P.GILL);
    g.rect(11, by + 3, 3, 1, P.GILL);
    g.rect(11, by + 5, 3, 1, P.GILL);
    // Cute wide-set eye & smile
    g.rect(21, by + 3, 1, 2, P.INK);
    g.px(22, by + 6, P.INK); g.px(23, by + 5, P.INK);
    g.px(20, by + 5, P.BLUSH);
    // Stubby pink legs
    if (legs === "walkA") {
      g.rect(11, by + 12, 3, 3, P.PINK_DARK);
      g.rect(18, by + 12, 3, 3, P.PINK);
    } else if (legs === "walkB") {
      g.rect(13, by + 12, 3, 3, P.PINK);
      g.rect(16, by + 12, 3, 3, P.PINK_DARK);
    } else {
      g.rect(11, by + 12, 3, 3, P.PINK);
      g.rect(18, by + 12, 3, 3, P.PINK);
    }
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 7);
    return g;
  }

  const by = (sit ? 15 : 14) + dy;
  const fy = dy < 0 ? 27 + dy : 27;
  // Iconic 3 fluffy coral-pink gill fronds sticking out BOTH sides of head!
  g.rect(6, by + 1, 3, 1, P.GILL); g.px(5, by + 1, P.GILL_DARK);
  g.rect(6, by + 3, 3, 1, P.GILL); g.px(5, by + 3, P.GILL_DARK);
  g.rect(6, by + 5, 3, 1, P.GILL); g.px(5, by + 5, P.GILL_DARK);
  g.rect(23, by + 1, 3, 1, P.GILL); g.px(26, by + 1, P.GILL_DARK);
  g.rect(23, by + 3, 3, 1, P.GILL); g.px(26, by + 3, P.GILL_DARK);
  g.rect(23, by + 5, 3, 1, P.GILL); g.px(26, by + 5, P.GILL_DARK);
  // Head & chubby body
  g.roundedRect(9, by, 14, 8, P.PINK);
  const bodyH = Math.min(7, 29 - (by + 7));
  g.roundedRect(10, by + 7, 12, bodyH, P.PINK);
  g.rect(12, by + 8, 8, Math.max(2, bodyH - 2), P.BELLY);
  // Wide adorable axolotl face
  drawEyePair(g, 11, 20, by + 3, eye);
  g.px(10, by + 5, P.BLUSH); g.px(21, by + 5, P.BLUSH);
  if (mouth === "happy") {
    g.rect(14, by + 5, 4, 1, P.INK);
    g.rect(15, by + 6, 2, 1, P.GILL);
  } else if (mouth === "surprised") {
    g.rect(15, by + 5, 2, 2, P.INK);
  } else {
    g.rect(14, by + 5, 4, 1, P.INK);
  }
  // Paws
  if (sit) {
    g.rect(11, 28, 3, 2, P.PINK_DARK);
    g.rect(18, 28, 3, 2, P.PINK_DARK);
  } else if (legs === "flailA" || legs === "flailB") {
    const f = legs === "flailA" ? 0 : 1;
    g.rect(11, fy + f, 3, 2, P.PINK);
    g.rect(18, fy + 1 - f, 3, 2, P.PINK);
  } else {
    g.rect(11, fy, 3, 3, P.PINK);
    g.rect(18, fy, 3, 3, P.PINK);
  }
  g.outline(P.OUTLINE);
  if (sparkle) drawSparkles(g, by - 4);
  if (showShadow) g.shadow(16, ART_BASELINE_Y, 6);
  return g;
}

// ============================================================================
// 6. PENGUIN — Plump charcoal-navy chibi penguin with snowy belly & orange beak!
// ============================================================================
function drawPenguin(opts = {}) {
  const {
    facing = "front", dy = 0, sit = false, sleep = false,
    eye = "open", mouth = "normal", legs = "stand", arms = "rest",
    sparkle = false, showShadow = true,
  } = opts;
  const g = new ArtGrid();
  const P = PENGUIN_PAL;

  if (sleep) {
    const by = 21 + dy;
    const sh = 30 - by;
    g.roundedRect(8, by, 16, sh, P.NAVY);
    g.roundedRect(11, by + 3, 10, sh - 3, P.WHITE);
    g.rect(15, by + 4, 2, 2, P.BEAK);
    drawEyePair(g, 12, 18, by + 2, "sleep");
    g.px(11, by + 5, P.BLUSH); g.px(20, by + 5, P.BLUSH);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 8);
    return g;
  }

  if (facing === "side") {
    const by = 14 + dy;
    g.roundedRect(10, by, 12, 14, P.NAVY);
    g.rect(12, by + 1, 7, 2, P.NAVY_HI);
    g.roundedRect(16, by + 5, 6, 8, P.WHITE);
    g.rect(11, by + 6, 5, 5, P.NAVY_DARK); // Flipper wing
    g.rect(22, by + 4, 3, 2, P.BEAK);
    g.rect(19, by + 2, 1, 2, P.INK);
    g.px(18, by + 5, P.BLUSH);
    if (legs === "walkA") {
      g.rect(11, by + 13, 3, 3, P.BEAK_DARK);
      g.rect(17, by + 13, 4, 3, P.BEAK);
    } else if (legs === "walkB") {
      g.rect(13, by + 13, 4, 3, P.BEAK);
      g.rect(16, by + 13, 3, 3, P.BEAK_DARK);
    } else {
      g.rect(12, by + 13, 3, 3, P.BEAK);
      g.rect(17, by + 13, 3, 3, P.BEAK);
    }
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 6);
    return g;
  }

  const by = (sit ? 15 : 14) + dy;
  const bh = Math.min(14, 29 - by);
  const fy = dy < 0 ? 27 + dy : 27;
  // Plump oval penguin body
  g.roundedRect(9, by, 14, bh, P.NAVY);
  g.rect(11, by + 1, 10, 2, P.NAVY_HI);
  // Heart-shaped snowy white face + belly patch!
  g.roundedRect(11, by + 3, 10, Math.min(10, bh - 4), P.WHITE);
  g.rect(15, by + 2, 2, 2, P.NAVY); // Cute widow's peak on forehead
  g.rect(11, by + bh - 3, 10, 2, P.WHITE_SHADE);
  // Flipper wings
  if (arms === "up") {
    g.rect(6, by + 5, 3, 4, P.NAVY_DARK);
    g.rect(23, by + 5, 3, 4, P.NAVY_DARK);
  } else {
    g.rect(7, by + 7, 2, 5, P.NAVY_DARK);
    g.rect(23, by + 7, 2, 5, P.NAVY_DARK);
  }
  // Eyes, orange beak & blush
  drawEyePair(g, 12, 19, by + 4, eye);
  g.rect(15, by + 6, 2, 2, P.BEAK);
  if (mouth === "happy" || mouth === "surprised") g.rect(15, by + 7, 2, 1, P.BEAK_DARK);
  g.px(11, by + 6, P.BLUSH); g.px(20, by + 6, P.BLUSH);
  // Orange webbed feet
  if (sit) {
    g.rect(11, 28, 3, 2, P.BEAK);
    g.rect(18, 28, 3, 2, P.BEAK);
  } else if (legs === "flailA" || legs === "flailB") {
    const f = legs === "flailA" ? 0 : 1;
    g.rect(11, fy + f, 3, 2, P.BEAK);
    g.rect(18, fy + 1 - f, 3, 2, P.BEAK);
  } else {
    g.rect(11, fy, 3, 3, P.BEAK);
    g.rect(18, fy, 3, 3, P.BEAK);
  }
  g.outline(P.OUTLINE);
  if (sparkle) drawSparkles(g, by - 4);
  if (showShadow) g.shadow(16, ART_BASELINE_Y, 6);
  return g;
}

// ============================================================================
// Standard 8-Animation Generator
// ============================================================================
function makeAnims(drawFn) {
  return {
    master: drawFn({}),
    zzz: [drawZzzFrame(0), drawZzzFrame(1), drawZzzFrame(2)],
    sheets: [
      {
        dir: "idle", file: "idle-sheet.png",
        art: [
          drawFn({ dy: 0, eye: "open" }),
          drawFn({ dy: 0, eye: "open" }),
          drawFn({ dy: 1, eye: "open" }),
          drawFn({ dy: 1, eye: "blink" }),
          drawFn({ dy: 0, eye: "open" }),
          drawFn({ dy: 0, eye: "open" }),
        ],
      },
      {
        dir: "walk", file: "walk-sheet.png",
        art: [
          drawFn({ facing: "side", dy: 0, legs: "walkA" }),
          drawFn({ facing: "side", dy: -1, legs: "walkA" }),
          drawFn({ facing: "side", dy: 0, legs: "stand" }),
          drawFn({ facing: "side", dy: 0, legs: "walkB" }),
          drawFn({ facing: "side", dy: -1, legs: "walkB" }),
          drawFn({ facing: "side", dy: 0, legs: "stand" }),
        ],
      },
      {
        dir: "sit", file: "sit-sheet.png",
        art: [
          drawFn({ dy: 0 }),
          drawFn({ dy: 1, sit: true }),
          drawFn({ dy: 0, sit: true, eye: "open" }),
          drawFn({ dy: 1, sit: true, eye: "open" }),
          drawFn({ dy: 0, sit: true, eye: "blink" }),
          drawFn({ dy: 1, sit: true, eye: "open" }),
        ],
      },
      {
        dir: "sleep", file: "sleep-sheet.png",
        art: [
          drawFn({ sleep: true, dy: 0 }),
          drawFn({ sleep: true, dy: 0 }),
          drawFn({ sleep: true, dy: 1 }),
          drawFn({ sleep: true, dy: 1 }),
          drawFn({ sleep: true, dy: 1 }),
          drawFn({ sleep: true, dy: 0 }),
        ],
      },
      {
        dir: "jump", file: "jump-sheet.png", allowAirborne: true,
        art: [
          drawFn({ dy: 1, sit: true }),
          drawFn({ dy: -2, arms: "up", eye: "happy", showShadow: false }),
          drawFn({ dy: -5, arms: "up", eye: "happy", mouth: "happy", showShadow: false }),
          drawFn({ dy: -3, arms: "up", eye: "open", showShadow: false }),
          drawFn({ dy: 0, legs: "stand" }),
          drawFn({ dy: 1, sit: true }),
        ],
      },
      {
        dir: "happy", file: "happy-sheet.png",
        art: [
          drawFn({ dy: 0, eye: "happy", mouth: "happy", arms: "up", sparkle: true }),
          drawFn({ dy: -1, eye: "happy", mouth: "happy", arms: "up", sparkle: false }),
          drawFn({ dy: 0, eye: "happy", mouth: "happy", arms: "rest", sparkle: true }),
          drawFn({ dy: -1, eye: "happy", mouth: "happy", arms: "up", sparkle: true }),
          drawFn({ dy: 0, eye: "happy", mouth: "happy", arms: "rest", sparkle: false }),
          drawFn({ dy: 0, eye: "happy", mouth: "happy", arms: "up", sparkle: true }),
        ],
      },
      {
        dir: "drag", file: "drag-sheet.png", allowAirborne: true,
        art: [
          drawFn({ dy: -2, arms: "up", legs: "flailA", eye: "wide", mouth: "surprised", showShadow: false }),
          drawFn({ dy: -2, arms: "up", legs: "flailB", eye: "wide", mouth: "surprised", showShadow: false }),
          drawFn({ dy: -1, arms: "up", legs: "flailA", eye: "wide", mouth: "surprised", showShadow: false }),
          drawFn({ dy: -2, arms: "up", legs: "flailB", eye: "wide", mouth: "surprised", showShadow: false }),
        ],
      },
      {
        dir: "fall", file: "fall-sheet.png", allowAirborne: true,
        art: [
          drawFn({ dy: -2, arms: "up", legs: "flailA", eye: "wide", mouth: "surprised", showShadow: false }),
          drawFn({ dy: -2, arms: "up", legs: "flailB", eye: "wide", mouth: "surprised", showShadow: false }),
        ],
      },
    ],
  };
}

// --- PNG Encoder & Validator ---
function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) {
    c ^= buf[i];
    for (let k = 0; k < 8; k++) c = (c >>> 1) ^ (0xedb88320 & -(c & 1));
  }
  return (c ^ 0xffffffff) >>> 0;
}
function makeChunk(type, data) {
  const len = Buffer.alloc(4); len.writeUInt32BE(data.length, 0);
  const typeBuf = Buffer.from(type, "ascii");
  const crcBuf = Buffer.alloc(4); crcBuf.writeUInt32BE(crc32(Buffer.concat([typeBuf, data])), 0);
  return Buffer.concat([len, typeBuf, data, crcBuf]);
}
function encodePng(width, height, rgba) {
  const raw = Buffer.alloc(height * (width * 4 + 1));
  for (let y = 0; y < height; y++) {
    const rowStart = y * (width * 4 + 1);
    raw[rowStart] = 0;
    Buffer.from(rgba.buffer, rgba.byteOffset + y * width * 4, width * 4).copy(raw, rowStart + 1);
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0); ihdr.writeUInt32BE(height, 4); ihdr[8] = 8; ihdr[9] = 6;
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    makeChunk("IHDR", ihdr),
    makeChunk("IDAT", zlib.deflateSync(raw, { level: 9 })),
    makeChunk("IEND", Buffer.alloc(0)),
  ]);
}
function writePng(filePath, width, height, rgba) {
  fs.mkdirSync(path.dirname(filePath), { recursive: true });
  fs.writeFileSync(filePath, encodePng(width, height, rgba));
}
function composeSheet64(artFrames) {
  const upscaled = artFrames.map((f) => f.upscale(EXPORT_SCALE));
  const width = upscaled.length * FRAME_SIZE;
  const out = new Uint8Array(width * FRAME_SIZE * 4);
  upscaled.forEach((u, idx) => {
    for (let y = 0; y < FRAME_SIZE; y++) {
      for (let x = 0; x < FRAME_SIZE; x++) {
        const si = (y * FRAME_SIZE + x) * 4;
        const di = (y * width + (idx * FRAME_SIZE + x)) * 4;
        out[di] = u.data[si]; out[di + 1] = u.data[si + 1]; out[di + 2] = u.data[si + 2]; out[di + 3] = u.data[si + 3];
      }
    }
  });
  return { width, height: FRAME_SIZE, data: out, frames64: upscaled };
}
function validateAndMeasure(label, frames64, allowedPal, opts = {}) {
  const { allowAirborne = false, isOverlay = false } = opts;
  const allowed = new Set(Object.values(allowedPal).map((h) => h.toUpperCase()));
  const issues = [];
  let minX = FRAME_SIZE, minY = FRAME_SIZE, maxX = -1, maxY = -1;
  frames64.forEach((f, idx) => {
    let fMaxY = -1;
    for (let y = 0; y < FRAME_SIZE; y++) {
      for (let x = 0; x < FRAME_SIZE; x++) {
        const i = (y * FRAME_SIZE + x) * 4;
        if (f.data[i + 3] !== 255) continue;
        if (x === 0 || x === FRAME_SIZE - 1 || y === 0 || y === FRAME_SIZE - 1) {
          issues.push(`${label}[${idx}]: clipped opaque pixel at (${x},${y})`);
        }
        const hex = "#" + [f.data[i], f.data[i + 1], f.data[i + 2]].map((v) => v.toString(16).padStart(2, "0")).join("").toUpperCase();
        if (!allowed.has(hex)) issues.push(`${label}[${idx}]: off-palette ${hex}`);
        if (x < minX) minX = x; if (x > maxX) maxX = x;
        if (y < minY) minY = y; if (y > maxY) maxY = y;
        if (y > fMaxY) fMaxY = y;
      }
    }
    if (!isOverlay && !allowAirborne && Math.abs(fMaxY - (BASELINE_Y + 1)) > 2) {
      issues.push(`${label}[${idx}]: baseline drift maxY=${fMaxY} (expected ${BASELINE_Y + 1})`);
    }
  });
  if (issues.length > 0) throw new Error(`Validation failed:\n${issues.join("\n")}`);
  return { label, frameCount: frames64.length, bounds: { x: minX, y: minY, width: maxX - minX + 1, height: maxY - minY + 1 } };
}
function buildPet(folder, masterFile, pal, anims) {
  const root = path.join(ASSETS_BASE, folder);
  const m64 = anims.master.upscale(EXPORT_SCALE);
  validateAndMeasure(`cozy/${folder}/master`, [m64], pal);
  writePng(path.join(root, "master", masterFile), FRAME_SIZE, FRAME_SIZE, m64.data);
  const summary = [];
  for (const s of anims.sheets) {
    const sheet = composeSheet64(s.art);
    summary.push(validateAndMeasure(`cozy/${folder}/${s.dir}`, sheet.frames64, pal, { allowAirborne: Boolean(s.allowAirborne) }));
    writePng(path.join(root, s.dir, s.file), sheet.width, sheet.height, sheet.data);
  }
  const zzz = composeSheet64(anims.zzz);
  validateAndMeasure(`cozy/${folder}/zzz`, zzz.frames64, pal, { isOverlay: true });
  writePng(path.join(root, "sleep", "zzz-overlay.png"), zzz.width, zzz.height, zzz.data);
  return summary;
}

const specs = [
  { folder: "capybara", master: "capybara-master.png", pal: CAPYBARA_PAL, anims: makeAnims(drawCapybara) },
  { folder: "frog", master: "frog-master.png", pal: FROG_PAL, anims: makeAnims(drawFrog) },
  { folder: "duck", master: "duck-master.png", pal: DUCK_PAL, anims: makeAnims(drawDuck) },
  { folder: "shiba", master: "shiba-master.png", pal: SHIBA_PAL, anims: makeAnims(drawShiba) },
  { folder: "axolotl", master: "axolotl-master.png", pal: AXOLOTL_PAL, anims: makeAnims(drawAxolotl) },
  { folder: "penguin", master: "penguin-master.png", pal: PENGUIN_PAL, anims: makeAnims(drawPenguin) },
];

const allReports = [];
for (const sp of specs) allReports.push(...buildPet(sp.folder, sp.master, sp.pal, sp.anims));
console.log("=== Cozy Pack (Capybara, Frog, Duck, Shiba, Axolotl, Penguin) Validation PASSED ===");
for (const r of allReports) {
  if (r.label.endsWith("/idle") || r.label.endsWith("/walk")) {
    console.log(`${r.label.padEnd(28)} | frames=${r.frameCount} | bounds=(${r.bounds.x},${r.bounds.y},${r.bounds.width}x${r.bounds.height})`);
  }
}

if (PREVIEW_OUT) {
  const ZOOM = 3, CELL = FRAME_SIZE * ZOOM, PAD = 6;
  const rows = specs.map(({ anims }) => [
    anims.master,
    anims.sheets[1].art[0],
    anims.sheets[1].art[3],
    anims.sheets[2].art[2],
    (() => { const c = new ArtGrid(); c.blit(anims.sheets[3].art[2]); c.blit(anims.zzz[1]); return c; })(),
    anims.sheets[4].art[2],
    anims.sheets[5].art[1],
    anims.sheets[6].art[0],
  ]);
  const outW = 8 * (CELL + PAD) + PAD;
  const outH = rows.length * (CELL + PAD) + PAD;
  const rgba = new Uint8Array(outW * outH * 4);
  for (let y = 0; y < outH; y++) {
    for (let x = 0; x < outW; x++) {
      const dark = ((Math.floor(x / 8) + Math.floor(y / 8)) % 2) === 0;
      const c = dark ? [44, 48, 58] : [54, 59, 72];
      const i = (y * outW + x) * 4;
      rgba[i] = c[0]; rgba[i + 1] = c[1]; rgba[i + 2] = c[2]; rgba[i + 3] = 255;
    }
  }
  rows.forEach((row, rIdx) => {
    row.forEach((art, cIdx) => {
      const f64 = art.upscale(EXPORT_SCALE);
      const ox = PAD + cIdx * (CELL + PAD);
      const oy = PAD + rIdx * (CELL + PAD);
      for (let gx = 0; gx < CELL; gx++) {
        const gi = ((oy + (BASELINE_Y + 1) * ZOOM) * outW + (ox + gx)) * 4;
        rgba[gi] = 88; rgba[gi + 1] = 104; rgba[gi + 2] = 132;
      }
      for (let fy = 0; fy < FRAME_SIZE; fy++) {
        for (let fx = 0; fx < FRAME_SIZE; fx++) {
          const si = (fy * FRAME_SIZE + fx) * 4;
          const a = f64.data[si + 3];
          if (a === 0) continue;
          const r = f64.data[si], g = f64.data[si + 1], b = f64.data[si + 2];
          for (let zy = 0; zy < ZOOM; zy++) {
            for (let zx = 0; zx < ZOOM; zx++) {
              const di = ((oy + fy * ZOOM + zy) * outW + (ox + fx * ZOOM + zx)) * 4;
              if (a === 255) { rgba[di] = r; rgba[di + 1] = g; rgba[di + 2] = b; }
              else {
                const inv = 255 - a;
                rgba[di] = Math.round((r * a + rgba[di] * inv) / 255);
                rgba[di + 1] = Math.round((g * a + rgba[di + 1] * inv) / 255);
                rgba[di + 2] = Math.round((b * a + rgba[di + 2] * inv) / 255);
              }
            }
          }
        }
      }
    });
  });
  writePng(PREVIEW_OUT, outW, outH, rgba);
  console.log("Saved Cozy Pack preview:", PREVIEW_OUT);
}
