import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const PROJECT_ROOT = path.resolve(__dirname, "..");
const ASSETS_BASE = path.join(PROJECT_ROOT, "src", "assets", "food");
const PREVIEW_OUT = process.argv[2] || null;

// Exact shared chunky retro pixel spec across ALL Perepet packs (32x32 -> 64x64, baseline row 61)
const ART_SIZE = 32;
const EXPORT_SCALE = 2;
const FRAME_SIZE = ART_SIZE * EXPORT_SCALE; // 64x64 px
const ART_BASELINE_Y = 30;
const BASELINE_Y = ART_BASELINE_Y * EXPORT_SCALE; // 60 (outline bottom on rows 60..61 flush on taskbar!)

const SHARED = {
  OUTLINE: "#3B2314",
  INK: "#23130C",
  BLUSH: "#EA947F",
  SPARKLE: "#FFE57F",
  ZZZ_FILL: "#FFF6E5",
  SHADOW: "#23130C",
};

const BREAD_PAL = {
  ...SHARED,
  CRUST: "#C87D36",     // Warm golden-baked toast crust
  CRUST_DARK: "#9A5A22",// Deep crust shadow & far limbs
  CRUMB: "#FFF1CF",     // Soft buttery bread interior
  BUTTER: "#F6D05A",    // Cute melting butter pat on forehead!
};

const MILK_PAL = {
  ...SHARED,
  CARTON: "#FFF9F0",    // Fresh creamy-white milk carton
  CARTON_SHADE: "#DFD7CE", // Side fold & far feet
  BLUE: "#5EA6E0",      // Classic cozy sky-blue carton stripe & roof
  BLUE_DARK: "#3D7AB5", // Carton crease accent
};

const EGG_PAL = {
  ...SHARED,
  WHITE: "#FFFBF0",     // Fluffy creamy fried egg white
  WHITE_SHADE: "#E6DDD0",// Cozy soft egg-white rim shade
  YOLK: "#FFBE33",      // Bright sunny golden egg yolk!
  YOLK_DARK: "#DF8B1A", // Warm lower yolk curve & far feet
  YOLK_LIGHT: "#FFE98A",// Sunny yolk highlight gleam
};

const VEGGIE_PAL = {
  ...SHARED,
  CROWN: "#4EA844",     // Lush leafy broccoli crown
  CROWN_DARK: "#317A2C",// Leafy tuft depth & far feet
  CROWN_LIGHT: "#7ED15E",// Fresh sunny crown bumps
  STEM: "#AEE07A",      // Cute chunky pale-green broccoli stem body!
  STEM_SHADE: "#7EBA52",
};

const POTATO_PAL = {
  ...SHARED,
  SKIN: "#C9955B",      // Cozy warm russet-gold potato body
  SKIN_DARK: "#9B6C3A", // Warm dimples & far feet
  SKIN_LIGHT: "#E3B882",// Soft highlight patch
  SPROUT: "#6EBE4C",    // Tiny adorable green sprout leaf on top!
  SPROUT_DARK: "#468C2E",
};

const FRUIT_PAL = {
  ...SHARED,
  BERRY: "#E34B4B",     // Juicy bright strawberry red
  BERRY_DARK: "#AD2D32",// Shade & far limbs
  BERRY_LIGHT: "#F77E78",// Glossy berry highlight
  LEAF: "#5BB84B",      // Cute green leafy crown
  LEAF_DARK: "#3B8730",
  SEED: "#FFE28A",      // Tiny golden strawberry seeds!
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
    this.data[i] = r;
    this.data[i + 1] = g;
    this.data[i + 2] = b;
    this.data[i + 3] = a;
  }

  alphaAt(x, y) {
    if (!this.inBounds(x, y)) return 0;
    return this.data[(y * this.width + x) * 4 + 3];
  }

  rect(x, y, w, h, hex, alpha = 255) {
    const x0 = Math.round(x);
    const y0 = Math.round(y);
    const x1 = x0 + Math.round(w);
    const y1 = y0 + Math.round(h);
    for (let py = y0; py < y1; py++) {
      for (let px = x0; px < x1; px++) {
        this.px(px, py, hex, alpha);
      }
    }
  }

  roundedRect(x, y, w, h, hex) {
    const x0 = Math.round(x);
    const y0 = Math.round(y);
    const rw = Math.round(w);
    const rh = Math.round(h);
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
        ) {
          border.push([x, y]);
        }
      }
    }
    for (const [x, y] of border) {
      this.px(x, y, hex, 255);
    }
  }

  shadow(cx, y, halfW) {
    const x0 = Math.round(cx - halfW);
    const x1 = Math.round(cx + halfW);
    for (let x = x0; x <= x1; x++) {
      if (this.inBounds(x, y) && this.alphaAt(x, y) === 0) {
        const edge = x === x0 || x === x1;
        this.px(x, y, SHARED.SHADOW, edge ? 36 : 68);
      }
    }
  }

  blit(src, dx = 0, dy = 0) {
    for (let y = 0; y < src.height; y++) {
      for (let x = 0; x < src.width; x++) {
        const si = (y * src.width + x) * 4;
        const sa = src.data[si + 3];
        if (sa === 0) continue;
        const tx = dx + x;
        const ty = dy + y;
        if (!this.inBounds(tx, ty)) continue;
        const di = (ty * this.width + tx) * 4;
        if (sa === 255 || this.data[di + 3] === 0) {
          this.data[di] = src.data[si];
          this.data[di + 1] = src.data[si + 1];
          this.data[di + 2] = src.data[si + 2];
          this.data[di + 3] = sa;
        }
      }
    }
  }

  upscale(scale = EXPORT_SCALE) {
    const outW = this.width * scale;
    const outH = this.height * scale;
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

function drawSparkles(g, sparkles) {
  for (const sp of sparkles) {
    g.px(sp.x, sp.y, SHARED.SPARKLE);
    if (sp.cross) {
      g.px(sp.x - 1, sp.y, SHARED.SPARKLE);
      g.px(sp.x + 1, sp.y, SHARED.SPARKLE);
      g.px(sp.x, sp.y - 1, SHARED.SPARKLE);
      g.px(sp.x, sp.y + 1, SHARED.SPARKLE);
    }
  }
}

function drawZzzFrame(frame, ox = 23, oy = 12) {
  const g = new ArtGrid();
  function drawZ(x, y) {
    const fg = new ArtGrid();
    fg.rect(x, y, 4, 1, SHARED.ZZZ_FILL);
    fg.px(x + 2, y + 1, SHARED.ZZZ_FILL);
    fg.px(x + 1, y + 2, SHARED.ZZZ_FILL);
    fg.rect(x, y + 3, 4, 1, SHARED.ZZZ_FILL);
    fg.outline(SHARED.OUTLINE);
    g.blit(fg);
  }
  if (frame === 0) {
    drawZ(ox, oy);
  } else if (frame === 1) {
    drawZ(ox - 1, oy);
    drawZ(ox + 2, oy - 6);
  } else {
    drawZ(ox, oy - 2);
    drawZ(ox + 3, oy - 8);
  }
  return g;
}

// Shared kawaii chibi face & stubby legs helper so all 6 food buddies feel like ONE cohesive world!
function drawChibiFace(g, cx, cy, opts = {}) {
  const { eye = "open", mouth = "smile", highlightHex = "#FFF6E5", side = false } = opts;
  if (side) {
    if (eye === "open") {
      g.rect(cx + 2, cy - 1, 1, 2, SHARED.INK);
    } else if (eye === "blink" || eye === "sleep") {
      g.rect(cx + 1, cy, 2, 1, SHARED.INK);
    } else if (eye === "wide") {
      g.rect(cx + 1, cy - 1, 2, 2, SHARED.INK);
      g.px(cx + 1, cy - 1, highlightHex);
    } else if (eye === "happy") {
      g.px(cx + 1, cy, SHARED.INK);
      g.px(cx + 2, cy - 1, SHARED.INK);
      g.px(cx + 3, cy, SHARED.INK);
    }
    g.px(cx, cy + 1, SHARED.BLUSH);
    if (mouth === "smile") {
      g.rect(cx + 2, cy + 2, 2, 1, SHARED.OUTLINE);
    } else if (mouth === "open") {
      g.rect(cx + 2, cy + 1, 2, 2, SHARED.OUTLINE);
    }
    return;
  }

  // Front kawaii face
  if (eye === "open") {
    g.rect(cx - 4, cy - 1, 1, 2, SHARED.INK);
    g.rect(cx + 3, cy - 1, 1, 2, SHARED.INK);
  } else if (eye === "wide") {
    g.rect(cx - 4, cy - 1, 2, 2, SHARED.INK);
    g.px(cx - 4, cy - 1, highlightHex);
    g.rect(cx + 2, cy - 1, 2, 2, SHARED.INK);
    g.px(cx + 2, cy - 1, highlightHex);
  } else if (eye === "blink" || eye === "sleep") {
    g.rect(cx - 4, cy, 2, 1, SHARED.INK);
    g.rect(cx + 2, cy, 2, 1, SHARED.INK);
  } else if (eye === "happy") {
    g.px(cx - 4, cy, SHARED.INK);
    g.px(cx - 3, cy - 1, SHARED.INK);
    g.px(cx - 2, cy, SHARED.INK);
    g.px(cx + 1, cy, SHARED.INK);
    g.px(cx + 2, cy - 1, SHARED.INK);
    g.px(cx + 3, cy, SHARED.INK);
  }

  g.px(cx - 5, cy + 1, SHARED.BLUSH);
  g.px(cx + 4, cy + 1, SHARED.BLUSH);

  if (mouth === "smile") {
    g.rect(cx - 1, cy + 1, 2, 1, SHARED.OUTLINE);
  } else if (mouth === "open") {
    g.rect(cx - 1, cy + 1, 2, 2, SHARED.OUTLINE);
    g.px(cx, cy + 2, SHARED.BLUSH);
  } else if (mouth === "surprised") {
    g.rect(cx - 1, cy + 1, 2, 2, SHARED.INK);
  }
}

function drawStubbyLegs(g, cx, baseTopY, col, colDark, mode, walkStep = 0) {
  if (mode === "stand") {
    const ly = Math.min(baseTopY, ART_BASELINE_Y - 3);
    g.rect(cx - 4, ly, 3, 3, col);
    g.rect(cx + 1, ly, 3, 3, col);
  } else if (mode === "squat") {
    g.rect(cx - 5, ART_BASELINE_Y - 2, 4, 2, col);
    g.rect(cx + 1, ART_BASELINE_Y - 2, 4, 2, col);
  } else if (mode === "sit") {
    g.rect(cx - 5, ART_BASELINE_Y - 2, 3, 2, col);
    g.rect(cx + 2, ART_BASELINE_Y - 2, 3, 2, col);
  } else if (mode === "tuck") {
    const ly = Math.min(baseTopY, ART_BASELINE_Y - 2);
    g.rect(cx - 4, ly, 3, 2, col);
    g.rect(cx + 1, ly, 3, 2, col);
  } else if (mode === "walk") {
    const steps = [
      { nearX: 2, nearY: 0, farX: -2, farY: 0 },
      { nearX: 1, nearY: 0, farX: -1, farY: -1 },
      { nearX: -1, nearY: -1, farX: 1, farY: 0 },
      { nearX: -2, nearY: 0, farX: 2, farY: 0 },
      { nearX: -1, nearY: -1, farX: 1, farY: 0 },
      { nearX: 1, nearY: 0, farX: -1, farY: -1 },
    ][walkStep];
    g.rect(cx + steps.farX, Math.min(baseTopY + steps.farY, ART_BASELINE_Y - 3), 3, 3, colDark);
    g.rect(cx - 2 + steps.nearX, Math.min(baseTopY + steps.nearY, ART_BASELINE_Y - 3), 3, 3, col);
  } else if (mode === "dangleL") {
    g.rect(cx - 4, baseTopY, 3, 4, col);
    g.rect(cx + 1, baseTopY, 3, 2, col);
  } else if (mode === "dangleR") {
    g.rect(cx - 4, baseTopY, 3, 2, col);
    g.rect(cx + 1, baseTopY, 3, 4, col);
  } else if (mode === "flailA") {
    g.rect(cx - 5, baseTopY - 1, 3, 3, col);
    g.rect(cx + 2, baseTopY, 3, 2, col);
  } else if (mode === "flailB") {
    g.rect(cx - 4, baseTopY, 3, 2, col);
    g.rect(cx + 2, baseTopY - 1, 3, 3, col);
  }
}

function drawStubbyArms(g, leftX, rightX, ay, col, mode) {
  if (mode === "rest") {
    g.rect(leftX - 2, ay, 2, 3, col);
    g.rect(rightX, ay, 2, 3, col);
  } else if (mode === "up") {
    g.rect(leftX - 2, ay - 3, 2, 3, col);
    g.rect(rightX, ay - 3, 2, 3, col);
  } else if (mode === "out") {
    g.rect(leftX - 3, ay, 3, 2, col);
    g.rect(rightX, ay, 3, 2, col);
  } else if (mode === "waveL") {
    g.rect(leftX - 2, ay - 3, 2, 3, col);
    g.rect(rightX, ay, 2, 3, col);
  } else if (mode === "waveR") {
    g.rect(leftX - 2, ay, 2, 3, col);
    g.rect(rightX, ay - 3, 2, 3, col);
  }
}

// ============================================================================
// FOOD 1: ROTI (COZY TOAST SLICE WITH MELTING BUTTER PAT!)
// ============================================================================
function drawBread(opts = {}) {
  const {
    cx = 16, dy = 0, eye = "open", mouth = "smile", arms = "rest",
    legs = "stand", walkStep = 0, side = false, sleeping = false,
    breath = 0, shadowW = 7, showShadow = true, sparkles = [],
  } = opts;
  const g = new ArtGrid();

  if (sleeping) {
    // Cozy toast lying flat & snoozing on the taskbar!
    const sy = 21 - breath;
    g.roundedRect(6, sy, 18, 9 + breath, BREAD_PAL.CRUST);
    g.roundedRect(8, sy + 2, 14, 5 + breath, BREAD_PAL.CRUMB);
    g.rect(11, sy - 1, 4, 2, BREAD_PAL.BUTTER);
    g.rect(17, sy + 4, 2, 1, SHARED.INK);
    g.px(15, sy + 5, SHARED.BLUSH);
    g.outline(BREAD_PAL.OUTLINE);
    if (showShadow) g.shadow(15, ART_BASELINE_Y, 10);
    return g;
  }

  const by = 14 + dy;
  drawStubbyLegs(g, cx, by + 13, BREAD_PAL.CRUST, BREAD_PAL.CRUST_DARK, legs, walkStep);
  if (!side) drawStubbyArms(g, cx - 7, cx + 7, by + 7, BREAD_PAL.CRUST, arms);

  // Iconic wide domed toast crown + square lower toast body!
  g.roundedRect(cx - 8, by - 2, 16, 6, BREAD_PAL.CRUST);
  g.rect(cx - 7, by + 2, 14, 12, BREAD_PAL.CRUST);
  // Warm golden-cream crumb interior
  g.roundedRect(cx - 6, by, 12, 4, BREAD_PAL.CRUMB);
  g.rect(cx - 5, by + 3, 10, 9, BREAD_PAL.CRUMB);
  // Cute square pat of melting butter on upper toast!
  g.rect(cx - 2, by + 1, 4, 3, BREAD_PAL.BUTTER);

  drawChibiFace(g, cx, by + 7, { eye, mouth, highlightHex: BREAD_PAL.CRUMB, side });
  g.outline(BREAD_PAL.OUTLINE);
  drawSparkles(g, sparkles);
  if (showShadow) g.shadow(cx, ART_BASELINE_Y, shadowW);
  return g;
}

// ============================================================================
// FOOD 2: SUSU (ICONIC GABLE-TOP MILK CARTON BUDDY!)
// ============================================================================
function drawMilk(opts = {}) {
  const {
    cx = 16, dy = 0, eye = "open", mouth = "smile", arms = "rest",
    legs = "stand", walkStep = 0, side = false, sleeping = false,
    breath = 0, shadowW = 7, showShadow = true, sparkles = [],
  } = opts;
  const g = new ArtGrid();

  if (sleeping) {
    // Tipped-over cozy gable-top milk carton snoozing on the taskbar!
    const sy = 21 - breath;
    const h = 9 + breath;
    // Main rectangular white carton lying on its side
    g.rect(6, sy, 14, h, MILK_PAL.CARTON);
    g.rect(6, sy + h - 2, 14, 2, MILK_PAL.CARTON_SHADE);
    // Classic blue milk stripe around lower body
    g.rect(8, sy, 3, h, MILK_PAL.BLUE);
    g.rect(8, sy + h - 2, 3, 2, MILK_PAL.BLUE_DARK);
    // Fold line + unmistakable triangular gable roof on the right!
    g.rect(20, sy, 1, h, MILK_PAL.BLUE_DARK);
    g.rect(21, sy + 1, 2, h - 2, MILK_PAL.BLUE);
    g.rect(23, sy + 2, 2, h - 4, MILK_PAL.BLUE);
    g.rect(25, sy + 3, 2, Math.max(2, h - 6), MILK_PAL.BLUE_DARK);
    // Sleeping eye + cozy blush
    g.rect(14, sy + 3, 2, 1, SHARED.INK);
    g.px(12, sy + 5, SHARED.BLUSH);
    g.outline(MILK_PAL.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 11);
    return g;
  }

  const by = 15 + dy;
  const bodyBottom = Math.min(by + 12, ART_BASELINE_Y - 1);
  const bodyH = Math.max(9, bodyBottom - by);
  drawStubbyLegs(g, cx, Math.min(by + 12, ART_BASELINE_Y - 3), MILK_PAL.BLUE, MILK_PAL.BLUE_DARK, legs, walkStep);

  if (side) {
    // Side profile: iconic triangular pitched gable-top carton silhouette!
    // Crisp upright sealed top crimp fin
    g.rect(cx - 1, by - 6, 3, 2, MILK_PAL.CARTON);
    g.rect(cx - 1, by - 6, 3, 1, MILK_PAL.BLUE_DARK);
    // Tall unmistakable triangular pitched roof (`/\`)
    g.rect(cx - 2, by - 4, 5, 1, MILK_PAL.BLUE);
    g.rect(cx - 3, by - 3, 7, 1, MILK_PAL.BLUE);
    g.rect(cx - 4, by - 2, 9, 1, MILK_PAL.BLUE);
    g.rect(cx - 5, by - 1, 11, 1, MILK_PAL.BLUE);
    // Iconic folded inner gable triangle crease
    g.px(cx, by - 3, MILK_PAL.CARTON_SHADE);
    g.rect(cx - 1, by - 2, 3, 1, MILK_PAL.BLUE_DARK);
    g.rect(cx - 2, by - 1, 5, 1, MILK_PAL.CARTON_SHADE);
    g.rect(cx - 5, by, 11, 1, MILK_PAL.BLUE_DARK);
    // Boxy white milk carton body + classic sky-blue lower stripe
    g.rect(cx - 5, by + 1, 11, bodyH - 1, MILK_PAL.CARTON);
    g.rect(cx - 5, by + 1, 2, bodyH - 1, MILK_PAL.CARTON_SHADE);
    g.rect(cx - 5, by + 7, 11, 3, MILK_PAL.BLUE);
    g.rect(cx - 5, by + 7, 2, 3, MILK_PAL.BLUE_DARK);
    drawChibiFace(g, cx, by + 4, { eye, mouth, highlightHex: MILK_PAL.CARTON, side: true });
  } else {
    drawStubbyArms(g, cx - 7, cx + 8, by + 6, MILK_PAL.CARTON_SHADE, arms);

    // Front 3/4 iconic gable-top milk carton!
    // 1. Crisp upright sealed top crimp ridge (narrower, sitting at the peak!)
    g.rect(cx - 5, by - 6, 8, 2, MILK_PAL.CARTON);
    g.rect(cx - 5, by - 6, 8, 1, MILK_PAL.CARTON_SHADE);
    g.rect(cx - 5, by - 5, 8, 1, MILK_PAL.OUTLINE); // crisp horizontal crimp seal line!

    // 2. Tall sloped sky-blue front roof + unmistakable right-side folded gable triangle!
    g.rect(cx - 6, by - 4, 9, 1, MILK_PAL.BLUE);
    g.px(cx + 3, by - 4, MILK_PAL.OUTLINE); // diagonal fold ridge!
    g.rect(cx - 6, by - 3, 9, 1, MILK_PAL.BLUE);
    g.px(cx - 4, by - 3, MILK_PAL.CARTON); // glossy roof shine
    g.px(cx + 3, by - 3, MILK_PAL.OUTLINE);
    g.px(cx + 4, by - 3, MILK_PAL.CARTON_SHADE);
    g.rect(cx - 7, by - 2, 10, 1, MILK_PAL.BLUE);
    g.px(cx + 3, by - 2, MILK_PAL.OUTLINE);
    g.rect(cx + 4, by - 2, 2, 1, MILK_PAL.CARTON_SHADE);
    g.px(cx + 5, by - 2, MILK_PAL.BLUE_DARK); // recessed triangle fold shadow
    g.rect(cx - 7, by - 1, 10, 1, MILK_PAL.BLUE);
    g.px(cx + 3, by - 1, MILK_PAL.OUTLINE);
    g.rect(cx + 4, by - 1, 3, 1, MILK_PAL.CARTON_SHADE);
    g.rect(cx + 4, by - 1, 2, 1, MILK_PAL.BLUE_DARK); // classic gable V-shadow!

    // 3. Crisp carton fold eave separating roof from rectangular box
    g.rect(cx - 7, by, 10, 1, MILK_PAL.OUTLINE);
    g.rect(cx + 3, by, 5, 1, MILK_PAL.OUTLINE);

    // 4. Rectangular milk carton body (wide white front + shaded right side panel)
    g.rect(cx - 7, by + 1, 10, bodyH - 1, MILK_PAL.CARTON);
    g.rect(cx + 3, by + 1, 1, bodyH - 1, MILK_PAL.CARTON_SHADE); // subtle vertical corner crease
    g.rect(cx + 4, by + 1, 4, bodyH - 1, MILK_PAL.CARTON_SHADE);

    // 5. Classic sky-blue lower label band wrapping around the box corner
    const stripeY = Math.min(by + 7, bodyBottom - 4);
    g.rect(cx - 7, stripeY, 10, 3, MILK_PAL.BLUE);
    g.rect(cx + 3, stripeY, 5, 3, MILK_PAL.BLUE_DARK);

    // Cute chibi face centered cleanly on the white front panel!
    drawChibiFace(g, cx - 2, by + 4, { eye, mouth, highlightHex: MILK_PAL.CARTON, side: false });
  }

  g.outline(MILK_PAL.OUTLINE);
  drawSparkles(g, sparkles);
  if (showShadow) g.shadow(cx, ART_BASELINE_Y, shadowW);
  return g;
}

// ============================================================================
// FOOD 3: TELUR (ADORABLE CHIBI SUNNY-SIDE-UP FRIED EGG BUDDY!)
// ============================================================================
function drawEgg(opts = {}) {
  const {
    cx = 16, dy = 0, eye = "open", mouth = "smile", arms = "rest",
    legs = "stand", walkStep = 0, side = false, sleeping = false,
    breath = 0, shadowW = 8, showShadow = true, sparkles = [],
  } = opts;
  const g = new ArtGrid();

  if (sleeping) {
    // Classic flat sunny-side-up fried egg snoozing cozily on the taskbar!
    const sy = 24;
    // Wavy flat egg-white puddle resting flush on baseline
    g.rect(7, sy - 1, 18, 2, EGG_PAL.WHITE);
    g.rect(5, sy + 1, 22, 4, EGG_PAL.WHITE);
    g.rect(6, sy + 4, 20, 2, EGG_PAL.WHITE_SHADE);
    // Plump sunny golden yolk dome breathing gently in the center!
    const yTop = sy - 4 - breath;
    g.roundedRect(11, yTop, 10, 7 + breath, EGG_PAL.YOLK);
    g.rect(12, yTop + 5 + breath, 8, 2, EGG_PAL.YOLK_DARK);
    g.rect(13, yTop + 1, 2, 1, EGG_PAL.WHITE); // glossy yolk highlight!
    // Cozy sleeping face right on the sunny yolk dome!
    g.rect(17, yTop + 3, 2, 1, SHARED.INK);
    g.px(15, yTop + 4, SHARED.BLUSH);
    g.outline(EGG_PAL.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 11);
    return g;
  }

  const by = 15 + dy;
  const bodyBottom = Math.min(by + 12, ART_BASELINE_Y - 1);
  const bodyH = Math.max(9, bodyBottom - by);
  drawStubbyLegs(g, cx, Math.min(by + 12, ART_BASELINE_Y - 3), EGG_PAL.YOLK, EGG_PAL.YOLK_DARK, legs, walkStep);

  if (side) {
    // Side profile: fluffy upright egg-white cloud + glossy golden yolk dome facing forward!
    g.rect(cx - 4, by - 5, 8, 1, EGG_PAL.WHITE);
    g.rect(cx - 5, by - 4, 10, 2, EGG_PAL.WHITE);
    g.roundedRect(cx - 6, by - 2, 12, bodyH + 2, EGG_PAL.WHITE);
    g.rect(cx - 5, by + bodyH - 2, 10, 2, EGG_PAL.WHITE_SHADE);
    // Plump sunny yolk bulging gently forward!
    g.roundedRect(cx - 2, by - 1, 8, 8, EGG_PAL.YOLK);
    g.rect(cx - 1, by + 6, 6, 1, EGG_PAL.YOLK_DARK);
    g.px(cx, by, EGG_PAL.WHITE);
    drawChibiFace(g, cx + 1, by + 3, { eye, mouth, highlightHex: EGG_PAL.WHITE, side: true });
  } else {
    drawStubbyArms(g, cx - 8, cx + 8, by + 5, EGG_PAL.WHITE_SHADE, arms);

    // 1. Fluffy organic wavy egg-white cloud silhouette (tall ~46px matching siblings!)
    g.rect(cx - 5, by - 5, 9, 1, EGG_PAL.WHITE);
    g.rect(cx - 7, by - 4, 13, 2, EGG_PAL.WHITE);
    g.rect(cx - 8, by - 2, 16, 4, EGG_PAL.WHITE);
    g.rect(cx - 9, by + 2, 18, 5, EGG_PAL.WHITE);
    g.rect(cx - 8, by + 7, 16, 3, EGG_PAL.WHITE);
    g.rect(cx - 6, by + 10, 12, 1, EGG_PAL.WHITE_SHADE);
    // Soft subtle shading under bottom curve of egg white
    g.rect(cx - 7, by + 9, 14, 1, EGG_PAL.WHITE_SHADE);

    // 2. Big plump sunny golden-orange yolk centered cleanly inside the fluffy egg white!
    g.roundedRect(cx - 5, by - 1, 10, 9, EGG_PAL.YOLK);
    g.rect(cx - 4, by + 7, 8, 1, EGG_PAL.YOLK_DARK);
    // Crisp white glossy shine & warm highlight on upper-left of yolk
    g.rect(cx - 3, by, 2, 1, EGG_PAL.WHITE);
    g.px(cx - 4, by + 1, EGG_PAL.YOLK_LIGHT);

    // 3. Cute kawaii chibi face right inside the sunny golden yolk!
    drawChibiFace(g, cx, by + 3, { eye, mouth, highlightHex: EGG_PAL.WHITE, side: false });
  }

  g.outline(EGG_PAL.OUTLINE);
  drawSparkles(g, sparkles);
  if (showShadow) g.shadow(cx, ART_BASELINE_Y, shadowW);
  return g;
}

// ============================================================================
// FOOD 4: SAYUR (COZY CHIBI BROCCOLI BUDDY!)
// ============================================================================
function drawVeggie(opts = {}) {
  const {
    cx = 16, dy = 0, eye = "open", mouth = "smile", arms = "rest",
    legs = "stand", walkStep = 0, side = false, sleeping = false,
    breath = 0, shadowW = 7, showShadow = true, sparkles = [],
  } = opts;
  const g = new ArtGrid();

  if (sleeping) {
    const sy = 20 - breath;
    // Fluffy broccoli crown flopped cozily on taskbar!
    g.roundedRect(6, sy, 14, 10 + breath, VEGGIE_PAL.CROWN);
    g.roundedRect(8, sy - 2, 8, 5, VEGGIE_PAL.CROWN_LIGHT);
    g.rect(9, sy + 5, 3, 2, VEGGIE_PAL.CROWN_DARK);
    g.roundedRect(17, sy + 3, 9, 7 + breath, VEGGIE_PAL.STEM);
    g.rect(20, sy + 5, 2, 1, SHARED.INK);
    g.px(19, sy + 7, SHARED.BLUSH);
    g.outline(VEGGIE_PAL.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 10);
    return g;
  }

  const by = 14 + dy;
  drawStubbyLegs(g, cx, by + 13, VEGGIE_PAL.STEM_SHADE, VEGGIE_PAL.CROWN_DARK, legs, walkStep);
  if (!side) drawStubbyArms(g, cx - 6, cx + 6, by + 8, VEGGIE_PAL.STEM_SHADE, arms);

  // Plump pale-green broccoli stem body
  g.roundedRect(cx - 6, by + 4, 12, 10, VEGGIE_PAL.STEM);
  g.rect(cx - 5, by + 12, 10, 2, VEGGIE_PAL.STEM_SHADE);

  // Iconic fluffy 3-puff leafy broccoli crown on top!
  g.roundedRect(cx - 9, by - 1, 7, 7, VEGGIE_PAL.CROWN);
  g.roundedRect(cx + 2, by - 1, 7, 7, VEGGIE_PAL.CROWN);
  g.roundedRect(cx - 5, by - 4, 10, 8, VEGGIE_PAL.CROWN);
  // Sunny broccoli floret highlights & shadow tufts
  g.rect(cx - 3, by - 3, 5, 2, VEGGIE_PAL.CROWN_LIGHT);
  g.rect(cx - 7, by, 3, 2, VEGGIE_PAL.CROWN_LIGHT);
  g.rect(cx + 4, by, 3, 2, VEGGIE_PAL.CROWN_LIGHT);
  g.rect(cx - 6, by + 4, 12, 1, VEGGIE_PAL.CROWN_DARK);

  drawChibiFace(g, cx, by + 8, { eye, mouth, highlightHex: VEGGIE_PAL.STEM, side });
  g.outline(VEGGIE_PAL.OUTLINE);
  drawSparkles(g, sparkles);
  if (showShadow) g.shadow(cx, ART_BASELINE_Y, shadowW);
  return g;
}

// ============================================================================
// FOOD 5: KENTANG (COZY CHIBI POTATO WITH TINY SPROUT!)
// ============================================================================
function drawPotato(opts = {}) {
  const {
    cx = 16, dy = 0, eye = "open", mouth = "smile", arms = "rest",
    legs = "stand", walkStep = 0, side = false, sleeping = false,
    breath = 0, shadowW = 7, showShadow = true, sparkles = [],
  } = opts;
  const g = new ArtGrid();

  if (sleeping) {
    const sy = 21 - breath;
    g.roundedRect(7, sy, 18, 9 + breath, POTATO_PAL.SKIN);
    g.rect(10, sy + 1, 5, 2, POTATO_PAL.SKIN_LIGHT);
    g.px(11, sy + 6, POTATO_PAL.SKIN_DARK);
    g.rect(15, sy - 3, 2, 3, POTATO_PAL.SPROUT_DARK);
    g.rect(17, sy - 4, 3, 2, POTATO_PAL.SPROUT);
    g.rect(19, sy + 4, 2, 1, SHARED.INK);
    g.px(17, sy + 6, SHARED.BLUSH);
    g.outline(POTATO_PAL.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 10);
    return g;
  }

  const by = 15 + dy;
  drawStubbyLegs(g, cx, by + 12, POTATO_PAL.SKIN_DARK, POTATO_PAL.OUTLINE, legs, walkStep);
  if (!side) drawStubbyArms(g, cx - 7, cx + 7, by + 6, POTATO_PAL.SKIN_DARK, arms);

  // Cute tiny sprout on top so it's unmistakably a happy potato buddy!
  g.rect(cx - 1, by - 4, 2, 3, POTATO_PAL.SPROUT_DARK);
  g.rect(cx - 4, by - 6, 3, 2, POTATO_PAL.SPROUT);
  g.rect(cx + 1, by - 6, 3, 2, POTATO_PAL.SPROUT);

  // Chubby organic slightly-pear-shaped cozy potato body!
  g.roundedRect(cx - 6, by - 1, 12, 6, POTATO_PAL.SKIN);
  g.roundedRect(cx - 7, by + 2, 14, 10, POTATO_PAL.SKIN);
  // Warm potato highlight & tiny natural potato dimples
  g.rect(cx - 4, by, 5, 2, POTATO_PAL.SKIN_LIGHT);
  g.px(cx - 5, by + 9, POTATO_PAL.SKIN_DARK);
  g.px(cx + 4, by + 3, POTATO_PAL.SKIN_DARK);
  g.px(cx + 5, by + 10, POTATO_PAL.SKIN_DARK);

  drawChibiFace(g, cx, by + 6, { eye, mouth, highlightHex: POTATO_PAL.SKIN_LIGHT, side });
  g.outline(POTATO_PAL.OUTLINE);
  drawSparkles(g, sparkles);
  if (showShadow) g.shadow(cx, ART_BASELINE_Y, shadowW);
  return g;
}

// ============================================================================
// FOOD 6: BUAH (JUICY CHIBI STRAWBERRY BUDDY!)
// ============================================================================
function drawFruit(opts = {}) {
  const {
    cx = 16, dy = 0, eye = "open", mouth = "smile", arms = "rest",
    legs = "stand", walkStep = 0, side = false, sleeping = false,
    breath = 0, shadowW = 7, showShadow = true, sparkles = [],
  } = opts;
  const g = new ArtGrid();

  if (sleeping) {
    const sy = 21 - breath;
    // Leafy green cap on left, plump red berry resting right
    g.rect(6, sy + 2, 4, 6 + breath, FRUIT_PAL.LEAF);
    g.roundedRect(9, sy, 15, 9 + breath, FRUIT_PAL.BERRY);
    g.rect(12, sy + 1, 5, 2, FRUIT_PAL.BERRY_LIGHT);
    g.px(13, sy + 6, FRUIT_PAL.SEED);
    g.px(21, sy + 3, FRUIT_PAL.SEED);
    g.rect(18, sy + 4, 2, 1, SHARED.INK);
    g.px(16, sy + 6, SHARED.BLUSH);
    g.outline(FRUIT_PAL.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 10);
    return g;
  }

  const by = 14 + dy;
  drawStubbyLegs(g, cx, by + 13, FRUIT_PAL.BERRY_DARK, FRUIT_PAL.OUTLINE, legs, walkStep);
  if (!side) drawStubbyArms(g, cx - 7, cx + 7, by + 6, FRUIT_PAL.BERRY_DARK, arms);

  // Iconic plump heart/berry silhouette (wider top shoulders, cozy rounded bottom!)
  g.roundedRect(cx - 7, by + 1, 14, 9, FRUIT_PAL.BERRY);
  g.roundedRect(cx - 6, by + 6, 12, 7, FRUIT_PAL.BERRY);
  g.rect(cx - 4, by + 12, 8, 1, FRUIT_PAL.BERRY_DARK);
  // Glossy berry highlight + tiny golden strawberry seeds!
  g.rect(cx - 5, by + 3, 2, 3, FRUIT_PAL.BERRY_LIGHT);
  g.px(cx - 5, by + 9, FRUIT_PAL.SEED);
  g.px(cx + 4, by + 3, FRUIT_PAL.SEED);
  g.px(cx + 5, by + 9, FRUIT_PAL.SEED);
  g.px(cx, by + 11, FRUIT_PAL.SEED);

  // Iconic leafy green strawberry crown & tiny stem!
  g.rect(cx - 1, by - 4, 2, 3, FRUIT_PAL.LEAF_DARK);
  g.rect(cx - 6, by - 2, 12, 3, FRUIT_PAL.LEAF);
  g.px(cx - 4, by + 1, FRUIT_PAL.LEAF);
  g.px(cx, by + 1, FRUIT_PAL.LEAF);
  g.px(cx + 4, by + 1, FRUIT_PAL.LEAF);

  drawChibiFace(g, cx, by + 6, { eye, mouth, highlightHex: FRUIT_PAL.SEED, side });
  g.outline(FRUIT_PAL.OUTLINE);
  drawSparkles(g, sparkles);
  if (showShadow) g.shadow(cx, ART_BASELINE_Y, shadowW);
  return g;
}

// Generic 8-animation sheet builder so ALL 6 food buddies share silky smooth, consistent animations!
function makeFoodAnims(drawFn) {
  return {
    master: drawFn({ dy: 0 }),
    zzz: Array.from({ length: 3 }, (_, i) => drawZzzFrame(i, 23, 12)),
    sheets: [
      {
        dir: "idle",
        file: "idle-sheet.png",
        art: [
          drawFn({ dy: 0, eye: "open" }),
          drawFn({ dy: -1, eye: "open" }),
          drawFn({ dy: -1, eye: "open" }),
          drawFn({ dy: 0, eye: "open" }),
          drawFn({ dy: 0, eye: "blink" }),
          drawFn({ dy: 0, eye: "open" }),
        ],
      },
      {
        dir: "walk",
        file: "walk-sheet.png",
        art: Array.from({ length: 6 }, (_, i) =>
          drawFn({
            dy: i === 1 || i === 4 ? 1 : 0,
            legs: "walk",
            walkStep: i,
            side: true,
          })
        ),
      },
      {
        dir: "sit",
        file: "sit-sheet.png",
        art: [
          drawFn({ dy: 0, legs: "stand" }),
          drawFn({ dy: 1, legs: "squat" }),
          drawFn({ dy: 2, legs: "sit", eye: "open", shadowW: 8 }),
          drawFn({ dy: 1, legs: "sit", eye: "open", shadowW: 8 }),
          drawFn({ dy: 2, legs: "sit", eye: "blink", shadowW: 8 }),
          drawFn({ dy: 2, legs: "sit", eye: "open", shadowW: 8 }),
        ],
      },
      {
        dir: "sleep",
        file: "sleep-sheet.png",
        art: [0, 0, 1, 1, 0, 0].map((breath) => drawFn({ sleeping: true, breath })),
      },
      {
        dir: "jump",
        file: "jump-sheet.png",
        allowAirborne: true,
        art: [
          drawFn({ dy: 2, legs: "squat", shadowW: 8 }),
          drawFn({ dy: -3, arms: "up", legs: "stand", eye: "wide", mouth: "open", shadowW: 5 }),
          drawFn({ dy: -6, arms: "up", legs: "tuck", eye: "happy", mouth: "open", shadowW: 4 }),
          drawFn({ dy: -3, arms: "out", legs: "tuck", shadowW: 5 }),
          drawFn({ dy: 2, arms: "out", legs: "squat", eye: "blink", shadowW: 8 }),
          drawFn({ dy: 0, arms: "rest", legs: "stand", shadowW: 7 }),
        ],
      },
      {
        dir: "happy",
        file: "happy-sheet.png",
        allowAirborne: true,
        art: [
          drawFn({ dy: 1, arms: "waveL", legs: "squat", eye: "happy", mouth: "open", sparkles: [{ x: 6, y: 7, cross: false }] }),
          drawFn({ dy: -2, arms: "up", legs: "tuck", eye: "happy", mouth: "open", shadowW: 5, sparkles: [{ x: 6, y: 6, cross: true }, { x: 26, y: 8, cross: false }] }),
          drawFn({ dy: -1, arms: "waveR", legs: "tuck", eye: "happy", mouth: "open", shadowW: 6, sparkles: [{ x: 26, y: 6, cross: true }] }),
          drawFn({ dy: 1, arms: "out", legs: "squat", eye: "happy", mouth: "smile", sparkles: [{ x: 7, y: 8, cross: false }] }),
          drawFn({ dy: -2, arms: "waveL", legs: "tuck", eye: "happy", mouth: "open", shadowW: 5, sparkles: [{ x: 6, y: 6, cross: true }] }),
          drawFn({ dy: 0, arms: "waveR", legs: "stand", eye: "happy", mouth: "smile", sparkles: [{ x: 26, y: 7, cross: false }] }),
        ],
      },
      {
        dir: "drag",
        file: "drag-sheet.png",
        allowAirborne: true,
        art: [
          drawFn({ dy: -2, arms: "out", legs: "dangleL", eye: "wide", mouth: "surprised", showShadow: false }),
          drawFn({ dy: -2, arms: "up", legs: "dangleR", eye: "wide", mouth: "surprised", showShadow: false }),
          drawFn({ dy: -2, arms: "out", legs: "dangleL", eye: "open", mouth: "surprised", showShadow: false }),
          drawFn({ dy: -2, arms: "up", legs: "dangleR", eye: "wide", mouth: "surprised", showShadow: false }),
        ],
      },
      {
        dir: "fall",
        file: "fall-sheet.png",
        allowAirborne: true,
        art: [
          drawFn({ dy: -2, arms: "up", legs: "flailA", eye: "wide", mouth: "surprised", showShadow: false }),
          drawFn({ dy: -2, arms: "out", legs: "flailB", eye: "wide", mouth: "surprised", showShadow: false }),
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
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length, 0);
  const typeBuf = Buffer.from(type, "ascii");
  const crcBuf = Buffer.alloc(4);
  crcBuf.writeUInt32BE(crc32(Buffer.concat([typeBuf, data])), 0);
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
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8;
  ihdr[9] = 6;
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
function buildFood(folder, masterFile, pal, anims) {
  const root = path.join(ASSETS_BASE, folder);
  const m64 = anims.master.upscale(EXPORT_SCALE);
  validateAndMeasure(`food/${folder}/master`, [m64], pal);
  writePng(path.join(root, "master", masterFile), FRAME_SIZE, FRAME_SIZE, m64.data);
  const summary = [];
  for (const s of anims.sheets) {
    const sheet = composeSheet64(s.art);
    summary.push(validateAndMeasure(`food/${folder}/${s.dir}`, sheet.frames64, pal, { allowAirborne: Boolean(s.allowAirborne) }));
    writePng(path.join(root, s.dir, s.file), sheet.width, sheet.height, sheet.data);
  }
  const zzz = composeSheet64(anims.zzz);
  validateAndMeasure(`food/${folder}/zzz`, zzz.frames64, pal, { isOverlay: true });
  writePng(path.join(root, "sleep", "zzz-overlay.png"), zzz.width, zzz.height, zzz.data);
  return summary;
}

const specs = [
  { folder: "bread", master: "bread-master.png", pal: BREAD_PAL, anims: makeFoodAnims(drawBread) },
  { folder: "milk", master: "milk-master.png", pal: MILK_PAL, anims: makeFoodAnims(drawMilk) },
  { folder: "egg", master: "egg-master.png", pal: EGG_PAL, anims: makeFoodAnims(drawEgg) },
  { folder: "veggie", master: "veggie-master.png", pal: VEGGIE_PAL, anims: makeFoodAnims(drawVeggie) },
  { folder: "potato", master: "potato-master.png", pal: POTATO_PAL, anims: makeFoodAnims(drawPotato) },
  { folder: "fruit", master: "fruit-master.png", pal: FRUIT_PAL, anims: makeFoodAnims(drawFruit) },
];

const allReports = [];
for (const sp of specs) {
  allReports.push(...buildFood(sp.folder, sp.master, sp.pal, sp.anims));
}
console.log("=== Food Pack (Bread, Milk, Egg, Veggie, Potato, Fruit) Validation PASSED ===");
for (const r of allReports) {
  if (r.label.endsWith("/idle") || r.label.endsWith("/walk")) {
    console.log(`${r.label.padEnd(24)} | frames=${r.frameCount} | bounds=(${r.bounds.x},${r.bounds.y},${r.bounds.width}x${r.bounds.height})`);
  }
}

if (PREVIEW_OUT) {
  const ZOOM = 3;
  const CELL = FRAME_SIZE * ZOOM;
  const PAD = 6;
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
              if (a === 255) {
                rgba[di] = r; rgba[di + 1] = g; rgba[di + 2] = b;
              } else {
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
  console.log("Saved Food Pack preview:", PREVIEW_OUT);
}
