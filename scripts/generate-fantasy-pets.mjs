import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const PROJECT_ROOT = path.resolve(__dirname, "..");
const ASSETS_BASE = path.join(PROJECT_ROOT, "src", "assets", "fantasy");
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

const SLIME_PAL = {
  ...SHARED,
  BODY: "#5CC8E6",      // Classic cozy RPG aqua-sky slime
  BODY_DARK: "#3796B8", // Translucent jelly shade
  BODY_LIGHT: "#9FE8FA",// Bright jelly rim
  SHINE: "#FFFBF2",     // Glossy jelly highlight droplet!
};

const DINO_PAL = {
  ...SHARED,
  SKIN: "#66BD62",      // Cozy chibi emerald dinosaur green
  SKIN_DARK: "#428E43", // Tail/far limb shade
  BELLY: "#F7E6B7",     // Warm cream dino belly
  SPIKE: "#F29D4B",     // Cute sunny orange back spikes!
};

const GHOST_PAL = {
  ...SHARED,
  SHEET: "#FFF8EE",     // Marshmallow cozy pixel ghost white
  SHADE: "#DED5E3",     // Soft dreamy lavender-gray ghost hem shade
  GLOW: "#BCE3FA",      // Subtle ectoplasm sparkle accent
};

const MUSHROOM_PAL = {
  ...SHARED,
  CAP: "#E04E45",       // Classic cozy red toadstool cap
  CAP_DARK: "#AA2E2C",  // Cap underside shadow
  SPOT: "#FFF6E5",      // Crisp cream mushroom spots
  STEM: "#F7E4C4",      // Warm chubby cream mushroom stem!
  STEM_DARK: "#D4BA93", // Far feet & rim shade
};

const DRAGON_PAL = {
  ...SHARED,
  SCALE: "#9E78D4",     // Cozy pastel purple-lavender baby dragon
  SCALE_DARK: "#6E4CA6",// Far limbs & tail shade
  BELLY: "#FFEAB8",     // Warm cream-gold dragon belly
  WING: "#F28B82",      // Cute coral-peach inner wings & belly ridges
  HORN: "#FFF4DC",      // Tiny ivory chibi horns!
};

const ROBOT_PAL = {
  ...SHARED,
  METAL: "#9DB5C2",     // Cozy retro steel-mint robot chassis
  METAL_DARK: "#6A8291",// Shaded chassis & far limbs
  METAL_LIGHT: "#CEE0EA",// Metallic top shine
  SCREEN: "#2A3342",    // Dark retro CRT face screen
  EYE_GLOW: "#7CF5B8",  // Cute glowing mint-cyan pixel LED eyes!
  ANTENNA: "#F06459",   // Bright retro red antenna bulb!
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

function drawSparkles(g, sparkles) {
  for (const sp of sparkles) {
    g.px(sp.x, sp.y, SHARED.SPARKLE);
    if (sp.cross) {
      g.px(sp.x - 1, sp.y, SHARED.SPARKLE); g.px(sp.x + 1, sp.y, SHARED.SPARKLE);
      g.px(sp.x, sp.y - 1, SHARED.SPARKLE); g.px(sp.x, sp.y + 1, SHARED.SPARKLE);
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
  if (frame === 0) drawZ(ox, oy);
  else if (frame === 1) { drawZ(ox - 1, oy); drawZ(ox + 2, oy - 6); }
  else { drawZ(ox, oy - 2); drawZ(ox + 3, oy - 8); }
  return g;
}

function drawChibiFace(g, cx, cy, opts = {}) {
  const { eye = "open", mouth = "smile", highlightHex = "#FFF6E5", side = false, eyeColor = SHARED.INK } = opts;
  if (side) {
    if (eye === "open") g.rect(cx + 2, cy - 1, 1, 2, eyeColor);
    else if (eye === "blink" || eye === "sleep") g.rect(cx + 1, cy, 2, 1, eyeColor);
    else if (eye === "wide") { g.rect(cx + 1, cy - 1, 2, 2, eyeColor); g.px(cx + 1, cy - 1, highlightHex); }
    else if (eye === "happy") { g.px(cx + 1, cy, eyeColor); g.px(cx + 2, cy - 1, eyeColor); g.px(cx + 3, cy, eyeColor); }
    g.px(cx, cy + 1, SHARED.BLUSH);
    if (mouth === "smile") g.rect(cx + 2, cy + 2, 2, 1, SHARED.OUTLINE);
    else if (mouth === "open") g.rect(cx + 2, cy + 1, 2, 2, SHARED.OUTLINE);
    return;
  }
  if (eye === "open") {
    g.rect(cx - 4, cy - 1, 1, 2, eyeColor);
    g.rect(cx + 3, cy - 1, 1, 2, eyeColor);
  } else if (eye === "wide") {
    g.rect(cx - 4, cy - 1, 2, 2, eyeColor); g.px(cx - 4, cy - 1, highlightHex);
    g.rect(cx + 2, cy - 1, 2, 2, eyeColor); g.px(cx + 2, cy - 1, highlightHex);
  } else if (eye === "blink" || eye === "sleep") {
    g.rect(cx - 4, cy, 2, 1, eyeColor);
    g.rect(cx + 2, cy, 2, 1, eyeColor);
  } else if (eye === "happy") {
    g.px(cx - 4, cy, eyeColor); g.px(cx - 3, cy - 1, eyeColor); g.px(cx - 2, cy, eyeColor);
    g.px(cx + 1, cy, eyeColor); g.px(cx + 2, cy - 1, eyeColor); g.px(cx + 3, cy, eyeColor);
  }
  g.px(cx - 5, cy + 1, SHARED.BLUSH);
  g.px(cx + 4, cy + 1, SHARED.BLUSH);
  if (mouth === "smile") g.rect(cx - 1, cy + 1, 2, 1, SHARED.OUTLINE);
  else if (mouth === "open") { g.rect(cx - 1, cy + 1, 2, 2, SHARED.OUTLINE); g.px(cx, cy + 2, SHARED.BLUSH); }
  else if (mouth === "surprised") g.rect(cx - 1, cy + 1, 2, 2, SHARED.INK);
}

function drawStubbyLegs(g, cx, baseTopY, col, colDark, mode, walkStep = 0) {
  if (mode === "stand") {
    const ly = Math.min(baseTopY, ART_BASELINE_Y - 3);
    g.rect(cx - 4, ly, 3, 3, col); g.rect(cx + 1, ly, 3, 3, col);
  } else if (mode === "squat") {
    g.rect(cx - 5, ART_BASELINE_Y - 2, 4, 2, col); g.rect(cx + 1, ART_BASELINE_Y - 2, 4, 2, col);
  } else if (mode === "sit") {
    g.rect(cx - 5, ART_BASELINE_Y - 2, 3, 2, col); g.rect(cx + 2, ART_BASELINE_Y - 2, 3, 2, col);
  } else if (mode === "tuck") {
    const ly = Math.min(baseTopY, ART_BASELINE_Y - 2);
    g.rect(cx - 4, ly, 3, 2, col); g.rect(cx + 1, ly, 3, 2, col);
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
    g.rect(cx - 4, baseTopY, 3, 4, col); g.rect(cx + 1, baseTopY, 3, 2, col);
  } else if (mode === "dangleR") {
    g.rect(cx - 4, baseTopY, 3, 2, col); g.rect(cx + 1, baseTopY, 3, 4, col);
  } else if (mode === "flailA") {
    g.rect(cx - 5, baseTopY - 1, 3, 3, col); g.rect(cx + 2, baseTopY, 3, 2, col);
  } else if (mode === "flailB") {
    g.rect(cx - 4, baseTopY, 3, 2, col); g.rect(cx + 2, baseTopY - 1, 3, 3, col);
  }
}

function drawStubbyArms(g, leftX, rightX, ay, col, mode) {
  if (mode === "rest") { g.rect(leftX - 2, ay, 2, 3, col); g.rect(rightX, ay, 2, 3, col); }
  else if (mode === "up") { g.rect(leftX - 2, ay - 3, 2, 3, col); g.rect(rightX, ay - 3, 2, 3, col); }
  else if (mode === "out") { g.rect(leftX - 3, ay, 3, 2, col); g.rect(rightX, ay, 3, 2, col); }
  else if (mode === "waveL") { g.rect(leftX - 2, ay - 3, 2, 3, col); g.rect(rightX, ay, 2, 3, col); }
  else if (mode === "waveR") { g.rect(leftX - 2, ay, 2, 3, col); g.rect(rightX, ay - 3, 2, 3, col); }
}

// ============================================================================
// FANTASY 1: SLIME (BOUNCY COZY AQUA RPG SLIME!)
// ============================================================================
function drawSlime(opts = {}) {
  const {
    cx = 16, dy = 0, eye = "open", mouth = "smile", legs = "stand",
    walkStep = 0, side = false, sleeping = false, breath = 0, shadowW = 9,
    showShadow = true, sparkles = [],
  } = opts;
  const g = new ArtGrid();

  if (sleeping) {
    // Melted cozy jelly puddle snoozing flat on taskbar!
    const sy = 23 - breath;
    const h = 7 + breath;
    g.rect(9, sy - 1, 14, 2, SLIME_PAL.BODY_LIGHT);
    g.roundedRect(5, sy, 22, h, SLIME_PAL.BODY);
    g.rect(6, sy + h - 2, 20, 2, SLIME_PAL.BODY_DARK);
    g.rect(9, sy + 1, 3, 1, SLIME_PAL.SHINE);
    g.rect(17, sy + 3, 2, 1, SHARED.INK);
    g.px(15, sy + 4, SHARED.BLUSH);
    g.outline(SLIME_PAL.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 11);
    return g;
  }

  // Squishy jelly bounce deformation!
  const isSquish = legs === "squat" || legs === "sit" || (legs === "walk" && (walkStep === 0 || walkStep === 3));
  const isStretch = dy <= -2 || (legs === "walk" && (walkStep === 2 || walkStep === 5));
  const baseBottom = Math.min(ART_BASELINE_Y - 1 + Math.min(dy, 0), ART_BASELINE_Y - 1);
  const w = isSquish ? 20 : isStretch ? 15 : 18;
  const h = isSquish ? 12 : isStretch ? 16 : 14;
  const topY = baseBottom - h + 1;
  const x0 = Math.round(cx - w / 2);

  // Classic peaked droplet RPG slime dome!
  g.rect(cx - 2, topY - 2, 4, 2, SLIME_PAL.BODY_LIGHT);
  g.rect(cx - 4, topY, 8, 2, SLIME_PAL.BODY_LIGHT);
  g.roundedRect(x0 + 1, topY + 1, w - 2, h - 1, SLIME_PAL.BODY);
  g.rect(x0, topY + 4, w, h - 4, SLIME_PAL.BODY);
  g.rect(x0 + 1, baseBottom - 2, w - 2, 3, SLIME_PAL.BODY_DARK);

  // Cute glossy jelly shine droplets on upper-left!
  g.rect(x0 + 3, topY + 3, 2, 2, SLIME_PAL.SHINE);
  g.px(x0 + 5, topY + 2, SLIME_PAL.SHINE);

  drawChibiFace(g, side ? cx + 1 : cx, baseBottom - 6, { eye, mouth, highlightHex: SLIME_PAL.SHINE, side });
  g.outline(SLIME_PAL.OUTLINE);
  drawSparkles(g, sparkles);
  if (showShadow) g.shadow(cx, ART_BASELINE_Y, shadowW);
  return g;
}

// ============================================================================
// FANTASY 2: DINO (CHIBI EMERALD BABY DINOSAUR WITH ORANGE SPIKES!)
// ============================================================================
function drawDino(opts = {}) {
  const {
    cx = 16, dy = 0, eye = "open", mouth = "smile", arms = "rest",
    legs = "stand", walkStep = 0, side = false, sleeping = false,
    breath = 0, shadowW = 8, showShadow = true, sparkles = [],
  } = opts;
  const g = new ArtGrid();

  if (sleeping) {
    const sy = 20 - breath;
    const h = 10 + breath;
    // Curled snoozing baby dino with cute orange spikes on back!
    g.rect(10, sy - 2, 2, 2, DINO_PAL.SPIKE);
    g.rect(14, sy - 2, 2, 2, DINO_PAL.SPIKE);
    g.rect(18, sy - 1, 2, 2, DINO_PAL.SPIKE);
    g.roundedRect(6, sy, 18, h, DINO_PAL.SKIN);
    g.rect(4, sy + 5, 4, 4, DINO_PAL.SKIN_DARK); // cozy curled tail
    g.rect(10, sy + h - 3, 10, 3, DINO_PAL.BELLY);
    g.rect(19, sy + 4, 2, 1, SHARED.INK);
    g.px(17, sy + 6, SHARED.BLUSH);
    g.outline(DINO_PAL.OUTLINE);
    if (showShadow) g.shadow(15, ART_BASELINE_Y, 10);
    return g;
  }

  const by = 14 + dy;
  const bodyBottom = Math.min(by + 13, ART_BASELINE_Y - 1);
  drawStubbyLegs(g, cx, Math.min(by + 13, ART_BASELINE_Y - 3), DINO_PAL.SKIN, DINO_PAL.SKIN_DARK, legs, walkStep);

  if (side) {
    // Side dino with cute chunky tail & orange dorsal spikes!
    g.rect(cx - 10, by + 7, 5, 4, DINO_PAL.SKIN_DARK);
    g.rect(cx - 11, by + 6, 3, 3, DINO_PAL.SKIN);
    // Orange dorsal spikes along head & back!
    g.rect(cx - 4, by - 4, 2, 2, DINO_PAL.SPIKE);
    g.rect(cx - 7, by, 2, 2, DINO_PAL.SPIKE);
    g.rect(cx - 8, by + 4, 2, 2, DINO_PAL.SPIKE);
    // Rounded chibi dino head + stout body
    g.roundedRect(cx - 5, by - 3, 12, 9, DINO_PAL.SKIN);
    g.roundedRect(cx - 6, by + 4, 11, Math.max(8, bodyBottom - (by + 4)), DINO_PAL.SKIN);
    g.rect(cx + 1, by + 6, 4, 6, DINO_PAL.BELLY);
    drawChibiFace(g, cx + 2, by + 1, { eye, mouth, highlightHex: DINO_PAL.BELLY, side: true });
  } else {
    drawStubbyArms(g, cx - 6, cx + 6, by + 7, DINO_PAL.SKIN, arms);
    // Cute orange crown spikes on top of head!
    g.rect(cx - 3, by - 5, 2, 2, DINO_PAL.SPIKE);
    g.rect(cx + 1, by - 5, 2, 2, DINO_PAL.SPIKE);
    // Big round chibi dino head + chubby cream-bellied torso
    g.roundedRect(cx - 7, by - 3, 14, 9, DINO_PAL.SKIN);
    g.roundedRect(cx - 6, by + 5, 12, Math.max(7, bodyBottom - (by + 5)), DINO_PAL.SKIN);
    g.roundedRect(cx - 4, by + 7, 8, 5, DINO_PAL.BELLY);
    drawChibiFace(g, cx, by + 2, { eye, mouth, highlightHex: DINO_PAL.BELLY, side: false });
  }

  g.outline(DINO_PAL.OUTLINE);
  drawSparkles(g, sparkles);
  if (showShadow) g.shadow(cx, ART_BASELINE_Y, shadowW);
  return g;
}

// ============================================================================
// FANTASY 3: GHOST (COZY FLOATING MARSHMALLOW PIXEL GHOST!)
// ============================================================================
function drawGhost(opts = {}) {
  const {
    cx = 16, dy = 0, eye = "open", mouth = "smile", arms = "rest",
    legs = "stand", walkStep = 0, side = false, sleeping = false,
    breath = 0, shadowW = 7, showShadow = true, sparkles = [],
  } = opts;
  const g = new ArtGrid();

  if (sleeping) {
    // Soft ghost sheet slumped cozily like a pillow on the taskbar!
    const sy = 21 - breath;
    const h = 9 + breath;
    g.roundedRect(6, sy, 20, h, GHOST_PAL.SHEET);
    g.rect(7, sy + h - 2, 18, 2, GHOST_PAL.SHADE);
    g.rect(17, sy + 4, 2, 1, SHARED.INK);
    g.px(15, sy + 5, SHARED.BLUSH);
    g.outline(GHOST_PAL.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 10);
    return g;
  }

  const by = 13 + dy;
  const waveShift = legs === "walk" ? (walkStep % 2) : 0;
  const bottomY = Math.min(by + 16, ART_BASELINE_Y - 1);

  if (!side) drawStubbyArms(g, cx - 7, cx + 7, by + 7, GHOST_PAL.SHEET, arms);

  // Plump rounded ghost head & body
  const halfW = side ? 6 : 7;
  g.roundedRect(cx - halfW, by - 2, halfW * 2, 15, GHOST_PAL.SHEET);
  g.rect(cx - halfW, by + 4, halfW * 2, Math.max(8, bottomY - (by + 4) - 1), GHOST_PAL.SHEET);
  // Subtle dreamy lavender lower hem shading
  g.rect(cx - halfW + 1, bottomY - 3, halfW * 2 - 2, 2, GHOST_PAL.SHADE);
  // Iconic 3-scallop wavy retro ghost hem touching baseline cleanly!
  g.rect(cx - halfW, bottomY - 2, 3, 3, GHOST_PAL.SHEET);
  g.rect(cx - 2 + waveShift, bottomY - 2, 4, 3, GHOST_PAL.SHEET);
  g.rect(cx + halfW - 3, bottomY - 2, 3, 3, GHOST_PAL.SHEET);

  drawChibiFace(g, side ? cx + 1 : cx, by + 4, { eye, mouth, highlightHex: GHOST_PAL.GLOW, side });
  g.outline(GHOST_PAL.OUTLINE);
  drawSparkles(g, sparkles);
  if (showShadow) g.shadow(cx, ART_BASELINE_Y, shadowW);
  return g;
}

// ============================================================================
// FANTASY 4: MUSHROOM (COZY RED-CAPPED TOADSTOOL PIXEL BUDDY!)
// ============================================================================
function drawMushroom(opts = {}) {
  const {
    cx = 16, dy = 0, eye = "open", mouth = "smile", arms = "rest",
    legs = "stand", walkStep = 0, side = false, sleeping = false,
    breath = 0, shadowW = 8, showShadow = true, sparkles = [],
  } = opts;
  const g = new ArtGrid();

  if (sleeping) {
    // Cozy toadstool hunkered down under its big red cap!
    const sy = 20 - breath;
    g.rect(9, sy - 2, 14, 2, MUSHROOM_PAL.CAP);
    g.roundedRect(5, sy, 22, 8 + breath, MUSHROOM_PAL.CAP);
    g.rect(7, sy + 6 + breath, 18, 2, MUSHROOM_PAL.CAP_DARK);
    g.rect(9, sy + 1, 3, 2, MUSHROOM_PAL.SPOT);
    g.rect(19, sy + 1, 3, 2, MUSHROOM_PAL.SPOT);
    g.rect(14, sy + 3, 2, 2, MUSHROOM_PAL.SPOT);
    // Tiny sleepy cream stem peeking underneath
    g.rect(11, sy + 8 + breath, 10, 2, MUSHROOM_PAL.STEM);
    g.rect(15, sy + 8 + breath, 2, 1, SHARED.INK);
    g.outline(MUSHROOM_PAL.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 11);
    return g;
  }

  const by = 14 + dy;
  const bodyBottom = Math.min(by + 13, ART_BASELINE_Y - 1);
  drawStubbyLegs(g, cx, Math.min(by + 13, ART_BASELINE_Y - 3), MUSHROOM_PAL.STEM, MUSHROOM_PAL.STEM_DARK, legs, walkStep);
  if (!side) drawStubbyArms(g, cx - 6, cx + 6, by + 7, MUSHROOM_PAL.STEM, arms);

  // Chubby cream stem body
  g.roundedRect(cx - 6, by + 3, 12, Math.max(8, bodyBottom - (by + 3)), MUSHROOM_PAL.STEM);
  g.rect(cx - 5, by + 3, 10, 2, MUSHROOM_PAL.STEM_DARK); // cozy shade right under mushroom cap!

  // Big iconic plump red toadstool dome cap with crisp cream spots!
  const capW = side ? 16 : 18;
  const capX = cx - Math.floor(capW / 2);
  g.rect(capX + 3, by - 5, capW - 6, 2, MUSHROOM_PAL.CAP);
  g.roundedRect(capX, by - 3, capW, 7, MUSHROOM_PAL.CAP);
  g.rect(capX + 1, by + 3, capW - 2, 1, MUSHROOM_PAL.CAP_DARK);
  // Iconic polka-dot cream spots!
  g.rect(capX + 3, by - 2, 3, 2, MUSHROOM_PAL.SPOT);
  g.rect(capX + capW - 6, by - 2, 3, 2, MUSHROOM_PAL.SPOT);
  g.rect(cx - 1, by - 4, 2, 2, MUSHROOM_PAL.SPOT);

  drawChibiFace(g, side ? cx + 1 : cx, by + 8, { eye, mouth, highlightHex: MUSHROOM_PAL.SPOT, side });
  g.outline(MUSHROOM_PAL.OUTLINE);
  drawSparkles(g, sparkles);
  if (showShadow) g.shadow(cx, ART_BASELINE_Y, shadowW);
  return g;
}

// ============================================================================
// FANTASY 5: DRAGON (CHIBI LAVENDER BABY DRAGON WITH LITTLE WINGS & HORNS!)
// ============================================================================
function drawDragon(opts = {}) {
  const {
    cx = 16, dy = 0, eye = "open", mouth = "smile", arms = "rest",
    legs = "stand", walkStep = 0, side = false, sleeping = false,
    breath = 0, shadowW = 8, showShadow = true, sparkles = [],
  } = opts;
  const g = new ArtGrid();

  if (sleeping) {
    const sy = 20 - breath;
    const h = 10 + breath;
    // Curled lavender dragon with tiny folded coral wing & ivory horn!
    g.roundedRect(6, sy, 18, h, DRAGON_PAL.SCALE);
    g.rect(4, sy + 5, 4, 3, DRAGON_PAL.SCALE_DARK);
    g.rect(10, sy - 2, 5, 4, DRAGON_PAL.WING);
    g.rect(21, sy - 2, 2, 2, DRAGON_PAL.HORN);
    g.rect(10, sy + h - 3, 10, 3, DRAGON_PAL.BELLY);
    g.rect(19, sy + 4, 2, 1, SHARED.INK);
    g.px(17, sy + 6, SHARED.BLUSH);
    g.outline(DRAGON_PAL.OUTLINE);
    if (showShadow) g.shadow(15, ART_BASELINE_Y, 10);
    return g;
  }

  const by = 14 + dy;
  const bodyBottom = Math.min(by + 13, ART_BASELINE_Y - 1);
  drawStubbyLegs(g, cx, Math.min(by + 13, ART_BASELINE_Y - 3), DRAGON_PAL.SCALE, DRAGON_PAL.SCALE_DARK, legs, walkStep);

  const wingFlap = dy <= -1 ? -2 : 0;
  if (side) {
    // Little pointed dragon tail + fluttering coral wing!
    g.rect(cx - 10, by + 7, 5, 3, DRAGON_PAL.SCALE_DARK);
    g.rect(cx - 11, by + 5, 2, 3, DRAGON_PAL.WING);
    g.roundedRect(cx - 9, by + 1 + wingFlap, 5, 5, DRAGON_PAL.WING);
    // Ivory horn on top of head
    g.rect(cx - 2, by - 5, 2, 3, DRAGON_PAL.HORN);
    g.roundedRect(cx - 5, by - 3, 11, 9, DRAGON_PAL.SCALE);
    g.roundedRect(cx - 5, by + 4, 10, Math.max(8, bodyBottom - (by + 4)), DRAGON_PAL.SCALE);
    g.rect(cx + 1, by + 6, 4, 6, DRAGON_PAL.BELLY);
    drawChibiFace(g, cx + 1, by + 1, { eye, mouth, highlightHex: DRAGON_PAL.HORN, side: true });
  } else {
    // Cute little coral bat-wings peeking behind shoulders!
    g.rect(cx - 10, by + 3 + wingFlap, 4, 5, DRAGON_PAL.WING);
    g.rect(cx + 6, by + 3 + wingFlap, 4, 5, DRAGON_PAL.WING);
    drawStubbyArms(g, cx - 6, cx + 6, by + 8, DRAGON_PAL.SCALE, arms);
    // Twin tiny ivory chibi dragon horns!
    g.rect(cx - 5, by - 5, 2, 3, DRAGON_PAL.HORN);
    g.rect(cx + 3, by - 5, 2, 3, DRAGON_PAL.HORN);
    // Round head + cream-bellied torso
    g.roundedRect(cx - 7, by - 3, 14, 9, DRAGON_PAL.SCALE);
    g.roundedRect(cx - 6, by + 5, 12, Math.max(7, bodyBottom - (by + 5)), DRAGON_PAL.SCALE);
    g.roundedRect(cx - 4, by + 7, 8, 5, DRAGON_PAL.BELLY);
    drawChibiFace(g, cx, by + 2, { eye, mouth, highlightHex: DRAGON_PAL.HORN, side: false });
  }

  g.outline(DRAGON_PAL.OUTLINE);
  drawSparkles(g, sparkles);
  if (showShadow) g.shadow(cx, ART_BASELINE_Y, shadowW);
  return g;
}

// ============================================================================
// FANTASY 6: ROBOT (COZY RETRO PIXEL BOT WITH GLOWING CRT VISOR & ANTENNA!)
// ============================================================================
function drawRobot(opts = {}) {
  const {
    cx = 16, dy = 0, eye = "open", mouth = "smile", arms = "rest",
    legs = "stand", walkStep = 0, side = false, sleeping = false,
    breath = 0, shadowW = 7, showShadow = true, sparkles = [],
  } = opts;
  const g = new ArtGrid();

  if (sleeping) {
    // Powered-down standby retro robot resting on taskbar!
    const sy = 20 - breath;
    g.rect(15, sy - 3, 2, 3, ROBOT_PAL.METAL_DARK);
    g.rect(14, sy - 4, 4, 2, ROBOT_PAL.ANTENNA);
    g.roundedRect(7, sy, 18, 10 + breath, ROBOT_PAL.METAL);
    g.rect(9, sy + 2, 14, 6, ROBOT_PAL.SCREEN);
    g.rect(11, sy + 5, 3, 1, ROBOT_PAL.EYE_GLOW);
    g.rect(18, sy + 5, 3, 1, ROBOT_PAL.EYE_GLOW);
    g.outline(ROBOT_PAL.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 10);
    return g;
  }

  const by = 15 + dy;
  const bodyBottom = Math.min(by + 12, ART_BASELINE_Y - 1);
  drawStubbyLegs(g, cx, Math.min(by + 12, ART_BASELINE_Y - 3), ROBOT_PAL.METAL_DARK, ROBOT_PAL.SCREEN, legs, walkStep);
  if (!side) drawStubbyArms(g, cx - 7, cx + 7, by + 7, ROBOT_PAL.METAL_DARK, arms);

  // Cute retro antenna + glowing red bulb!
  g.rect(cx - 1, by - 5, 2, 2, ROBOT_PAL.METAL_DARK);
  g.rect(cx - 2, by - 6, 4, 2, ROBOT_PAL.ANTENNA);

  if (side) {
    g.roundedRect(cx - 5, by - 3, 11, 9, ROBOT_PAL.METAL);
    g.rect(cx - 4, by - 2, 9, 1, ROBOT_PAL.METAL_LIGHT);
    g.rect(cx, by - 1, 5, 6, ROBOT_PAL.SCREEN);
    // Glowing LED visor eye
    if (eye === "blink" || eye === "sleep") g.rect(cx + 2, by + 2, 2, 1, ROBOT_PAL.EYE_GLOW);
    else if (eye === "happy") { g.px(cx + 1, by + 2, ROBOT_PAL.EYE_GLOW); g.px(cx + 2, by + 1, ROBOT_PAL.EYE_GLOW); g.px(cx + 3, by + 2, ROBOT_PAL.EYE_GLOW); }
    else g.rect(cx + 2, by + 1, 2, 2, ROBOT_PAL.EYE_GLOW);
    g.roundedRect(cx - 5, by + 6, 10, Math.max(6, bodyBottom - (by + 6)), ROBOT_PAL.METAL);
    g.rect(cx - 3, by + 8, 6, 3, ROBOT_PAL.METAL_DARK);
  } else {
    // Cute boxy-rounded retro head + dark CRT visor screen!
    g.roundedRect(cx - 7, by - 3, 14, 9, ROBOT_PAL.METAL);
    g.rect(cx - 6, by - 2, 12, 1, ROBOT_PAL.METAL_LIGHT);
    g.roundedRect(cx - 5, by - 1, 10, 6, ROBOT_PAL.SCREEN);
    // Expressive glowing mint-cyan LED eyes inside CRT screen!
    if (eye === "open") {
      g.rect(cx - 4, by + 1, 2, 2, ROBOT_PAL.EYE_GLOW);
      g.rect(cx + 2, by + 1, 2, 2, ROBOT_PAL.EYE_GLOW);
    } else if (eye === "wide") {
      g.rect(cx - 4, by, 2, 3, ROBOT_PAL.EYE_GLOW);
      g.rect(cx + 2, by, 2, 3, ROBOT_PAL.EYE_GLOW);
    } else if (eye === "blink" || eye === "sleep") {
      g.rect(cx - 4, by + 2, 2, 1, ROBOT_PAL.EYE_GLOW);
      g.rect(cx + 2, by + 2, 2, 1, ROBOT_PAL.EYE_GLOW);
    } else if (eye === "happy") {
      g.px(cx - 4, by + 2, ROBOT_PAL.EYE_GLOW); g.px(cx - 3, by + 1, ROBOT_PAL.EYE_GLOW); g.px(cx - 2, by + 2, ROBOT_PAL.EYE_GLOW);
      g.px(cx + 1, by + 2, ROBOT_PAL.EYE_GLOW); g.px(cx + 2, by + 1, ROBOT_PAL.EYE_GLOW); g.px(cx + 3, by + 2, ROBOT_PAL.EYE_GLOW);
    }
    if (mouth === "open") g.rect(cx - 1, by + 3, 2, 1, ROBOT_PAL.ANTENNA);
    // Compact retro metal torso with tiny glowing chest indicator!
    g.roundedRect(cx - 6, by + 6, 12, Math.max(6, bodyBottom - (by + 6)), ROBOT_PAL.METAL);
    g.rect(cx - 4, by + 8, 8, 3, ROBOT_PAL.METAL_DARK);
    g.rect(cx - 2, by + 9, 2, 1, ROBOT_PAL.EYE_GLOW);
    g.rect(cx + 1, by + 9, 1, 1, ROBOT_PAL.ANTENNA);
  }

  g.outline(ROBOT_PAL.OUTLINE);
  drawSparkles(g, sparkles);
  if (showShadow) g.shadow(cx, ART_BASELINE_Y, shadowW);
  return g;
}

function makeFantasyAnims(drawFn) {
  return {
    master: drawFn({ dy: 0, eye: "open", legs: "stand" }),
    zzz: [0, 1, 2].map((f) => drawZzzFrame(f)),
    sheets: [
      {
        dir: "idle",
        file: "idle-sheet.png",
        art: [
          drawFn({ dy: 0, eye: "open" }),
          drawFn({ dy: 0, eye: "open" }),
          drawFn({ dy: 1, eye: "open" }),
          drawFn({ dy: 1, eye: "blink" }),
          drawFn({ dy: 0, eye: "open" }),
          drawFn({ dy: 0, eye: "open", arms: "waveR" }),
        ],
      },
      {
        dir: "walk",
        file: "walk-sheet.png",
        art: Array.from({ length: 6 }, (_, i) =>
          drawFn({ dy: i === 1 || i === 4 ? 1 : 0, legs: "walk", walkStep: i, side: true })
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
function buildFantasy(folder, masterFile, pal, anims) {
  const root = path.join(ASSETS_BASE, folder);
  const m64 = anims.master.upscale(EXPORT_SCALE);
  validateAndMeasure(`fantasy/${folder}/master`, [m64], pal);
  writePng(path.join(root, "master", masterFile), FRAME_SIZE, FRAME_SIZE, m64.data);
  const summary = [];
  for (const s of anims.sheets) {
    const sheet = composeSheet64(s.art);
    summary.push(validateAndMeasure(`fantasy/${folder}/${s.dir}`, sheet.frames64, pal, { allowAirborne: Boolean(s.allowAirborne) }));
    writePng(path.join(root, s.dir, s.file), sheet.width, sheet.height, sheet.data);
  }
  const zzz = composeSheet64(anims.zzz);
  validateAndMeasure(`fantasy/${folder}/zzz`, zzz.frames64, pal, { isOverlay: true });
  writePng(path.join(root, "sleep", "zzz-overlay.png"), zzz.width, zzz.height, zzz.data);
  return summary;
}

const specs = [
  { folder: "slime", master: "slime-master.png", pal: SLIME_PAL, anims: makeFantasyAnims(drawSlime) },
  { folder: "dino", master: "dino-master.png", pal: DINO_PAL, anims: makeFantasyAnims(drawDino) },
  { folder: "ghost", master: "ghost-master.png", pal: GHOST_PAL, anims: makeFantasyAnims(drawGhost) },
  { folder: "mushroom", master: "mushroom-master.png", pal: MUSHROOM_PAL, anims: makeFantasyAnims(drawMushroom) },
  { folder: "dragon", master: "dragon-master.png", pal: DRAGON_PAL, anims: makeFantasyAnims(drawDragon) },
  { folder: "robot", master: "robot-master.png", pal: ROBOT_PAL, anims: makeFantasyAnims(drawRobot) },
];

const allReports = [];
for (const sp of specs) allReports.push(...buildFantasy(sp.folder, sp.master, sp.pal, sp.anims));
console.log("=== Fantasy Pack (Slime, Dino, Ghost, Mushroom, Dragon, Robot) Validation PASSED ===");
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
  console.log("Saved Fantasy Pack preview:", PREVIEW_OUT);
}
