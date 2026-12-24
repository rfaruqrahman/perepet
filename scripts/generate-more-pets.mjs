import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const PROJECT_ROOT = path.resolve(__dirname, "..");
const ASSETS_BASE = path.join(PROJECT_ROOT, "src", "assets");
const PREVIEW_OUT = process.argv[2] || null;

// Exact shared chunky retro pixel spec (32x32 art grid -> 64x64 PNG, baseline row 61)
const ART_SIZE = 32;
const EXPORT_SCALE = 2;
const FRAME_SIZE = ART_SIZE * EXPORT_SCALE; // 64x64 px
const ART_BASELINE_Y = 30;
const BASELINE_Y = ART_BASELINE_Y * EXPORT_SCALE; // 60 (outline ends on rows 60..61 flush on taskbar!)

const SHARED = {
  OUTLINE: "#3B2314",
  INK: "#23130C",
  BLUSH: "#EA947F",
  SPARKLE: "#FFE57F",
  ZZZ_FILL: "#FFF6E5",
  SHADOW: "#23130C",
};

const TURTLE_PAL = {
  ...SHARED,
  SKIN: "#66B58E",      // Soft sage-mint turtle skin (distinct from caterpillar leaf green!)
  SKIN_SHADE: "#448A6A",// Far legs & under-chin depth
  SHELL: "#6E7F3B",     // Cozy olive-moss dome shell
  SHELL_DARK: "#4E5C27",// Shell hex/ridge pattern
  SHELL_RIM: "#EAD5A2", // Warm sandy-cream shell rim & belly
};

const SNAIL_PAL = {
  ...SHARED,
  BODY: "#F2D2A9",      // Warm honey-cream snail body
  BODY_SHADE: "#D4A878",// Soft belly foot & far stalk
  SHELL: "#D98052",     // Cozy terracotta-cinnamon shell
  SHELL_SPIRAL: "#9A4A28", // Unmistakable dark-cinnamon spiral swirl
  SHELL_LIGHT: "#F2AC7E",  // Warm upper shell dome highlight
};

const HEDGEHOG_PAL = {
  ...SHARED,
  QUILL: "#7A5B4B",     // Cozy taupe-cocoa hedgehog spines
  QUILL_DARK: "#553B2E",// Deep spike accents
  QUILL_TIP: "#C9B09A", // Light banded quill highlights
  FACE: "#F8EAD3",      // Creamy-vanilla face & belly
  PAW: "#D89A8A",       // Tiny dusty-peach paws & inner ears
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
            out[di] = r;
            out[di + 1] = g;
            out[di + 2] = b;
            out[di + 3] = a;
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

function drawZzzFrame(frame, ox = 23, oy = 13) {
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

// ============================================================================
// CHARACTER 4: KURA-KURA (COZY CHIBI TURTLE) — Simple Chunky 32x32
// ============================================================================

function drawTurtleShell(g, sx, sy) {
  // Chunky rounded dome shell (14x9 art-px) with olive hex pattern & sandy rim!
  g.rect(sx + 4, sy, 6, 1, TURTLE_PAL.SHELL);
  g.rect(sx + 2, sy + 1, 10, 2, TURTLE_PAL.SHELL);
  g.rect(sx + 1, sy + 3, 12, 3, TURTLE_PAL.SHELL);
  g.rect(sx, sy + 6, 14, 2, TURTLE_PAL.SHELL);

  // Cozy clean geometric turtle shell scute pattern!
  g.rect(sx + 4, sy + 2, 6, 1, TURTLE_PAL.SHELL_DARK);
  g.rect(sx + 4, sy + 3, 1, 3, TURTLE_PAL.SHELL_DARK);
  g.rect(sx + 9, sy + 3, 1, 3, TURTLE_PAL.SHELL_DARK);
  g.rect(sx + 1, sy + 5, 12, 1, TURTLE_PAL.SHELL_DARK);
  g.px(sx + 6, sy + 1, TURTLE_PAL.SHELL_DARK);
  g.px(sx + 7, sy + 1, TURTLE_PAL.SHELL_DARK);

  // Sandy-cream lower shell rim + plastron belly
  g.rect(sx, sy + 7, 14, 2, TURTLE_PAL.SHELL_RIM);
  g.rect(sx + 2, sy + 9, 10, 1, TURTLE_PAL.SHELL_RIM);
}

function drawTurtleHead(g, hx, hy, opts = {}) {
  const { eye = "open", mouth = "smile" } = opts;
  // Plump neck & cute round chibi turtle head facing right
  g.rect(hx - 4, hy + 1, 3, 4, TURTLE_PAL.SKIN_SHADE);
  g.roundedRect(hx - 3, hy - 3, 8, 7, TURTLE_PAL.SKIN);
  g.rect(hx - 2, hy + 3, 6, 1, TURTLE_PAL.SKIN_SHADE);

  // Expressive eye
  if (eye === "open") {
    g.rect(hx + 2, hy - 1, 1, 2, TURTLE_PAL.INK);
  } else if (eye === "wide") {
    g.rect(hx + 1, hy - 1, 2, 2, TURTLE_PAL.INK);
    g.px(hx + 1, hy - 1, TURTLE_PAL.SHELL_RIM);
  } else if (eye === "blink" || eye === "sleep") {
    g.rect(hx + 1, hy, 2, 1, TURTLE_PAL.INK);
  } else if (eye === "happy") {
    g.px(hx + 1, hy, TURTLE_PAL.INK);
    g.px(hx + 2, hy - 1, TURTLE_PAL.INK);
    g.px(hx + 3, hy, TURTLE_PAL.INK);
  }

  // Cute rosy cheek
  g.px(hx, hy + 1, TURTLE_PAL.BLUSH);

  // Friendly mouth
  if (mouth === "smile") {
    g.rect(hx + 2, hy + 2, 2, 1, TURTLE_PAL.OUTLINE);
  } else if (mouth === "open") {
    g.rect(hx + 2, hy + 1, 2, 2, TURTLE_PAL.OUTLINE);
    g.px(hx + 2, hy + 2, TURTLE_PAL.BLUSH);
  } else if (mouth === "surprised") {
    g.rect(hx + 2, hy + 1, 2, 2, TURTLE_PAL.INK);
  }
}

function drawTurtleSide(opts = {}) {
  const {
    sx = 7,
    sy = 17,
    headDx = 0,
    headDy = 0,
    eye = "open",
    mouth = "smile",
    legs = "stand", // "stand" | "tuck" | "squat" | "walk" | "paddleA" | "paddleB" | "flailA" | "flailB"
    walkStep = 0,
    tucked = false,
    showShadow = true,
    shadowW = 9,
    sparkles = [],
  } = opts;

  const g = new ArtGrid();

  // Tiny cute stubby turtle tail on left!
  if (!tucked) {
    g.rect(sx - 2, sy + 7, 2, 2, TURTLE_PAL.SKIN);
  }

  // Legs beneath shell
  if (legs === "stand") {
    // Far legs (darker shade)
    g.rect(sx + 3, ART_BASELINE_Y - 3, 3, 3, TURTLE_PAL.SKIN_SHADE);
    g.rect(sx + 10, ART_BASELINE_Y - 3, 3, 3, TURTLE_PAL.SKIN_SHADE);
    // Near legs (mint skin)
    g.rect(sx + 1, ART_BASELINE_Y - 3, 3, 3, TURTLE_PAL.SKIN);
    g.rect(sx + 8, ART_BASELINE_Y - 3, 3, 3, TURTLE_PAL.SKIN);
  } else if (legs === "squat") {
    g.rect(sx + 1, ART_BASELINE_Y - 2, 4, 2, TURTLE_PAL.SKIN);
    g.rect(sx + 9, ART_BASELINE_Y - 2, 4, 2, TURTLE_PAL.SKIN);
  } else if (legs === "tuck") {
    // Grounded or airborne tucked paws (clamped cleanly above ART_BASELINE_Y)
    const ty = Math.min(sy + 9, ART_BASELINE_Y - 2);
    g.rect(sx + 2, ty, 3, 2, TURTLE_PAL.SKIN_SHADE);
    g.rect(sx + 9, ty, 3, 2, TURTLE_PAL.SKIN_SHADE);
  } else if (legs === "walk") {
    const stride = [
      { nf: 1, nb: -1, ff: -1, fb: 1, nfy: 0, nby: 0 },
      { nf: 0, nb: 0, ff: 0, fb: 0, nfy: -1, nby: 0 },
      { nf: -1, nb: 1, ff: 1, fb: -1, nfy: 0, nby: -1 },
      { nf: -1, nb: 1, ff: 1, fb: -1, nfy: 0, nby: 0 },
      { nf: 0, nb: 0, ff: 0, fb: 0, nfy: 0, nby: -1 },
      { nf: 1, nb: -1, ff: -1, fb: 1, nfy: -1, nby: 0 },
    ][walkStep];
    g.rect(sx + 3 + stride.fb, ART_BASELINE_Y - 3, 3, 3, TURTLE_PAL.SKIN_SHADE);
    g.rect(sx + 10 + stride.ff, ART_BASELINE_Y - 3, 3, 3, TURTLE_PAL.SKIN_SHADE);
    g.rect(sx + 1 + stride.nb, ART_BASELINE_Y - 3 + stride.nby, 3, 3, TURTLE_PAL.SKIN);
    g.rect(sx + 8 + stride.nf, ART_BASELINE_Y - 3 + stride.nfy, 3, 3, TURTLE_PAL.SKIN);
  } else if (legs === "paddleA") {
    g.rect(sx + 1, sy + 9, 3, 4, TURTLE_PAL.SKIN);
    g.rect(sx + 5, sy + 9, 3, 3, TURTLE_PAL.SKIN_SHADE);
    g.rect(sx + 9, sy + 9, 3, 3, TURTLE_PAL.SKIN);
    g.rect(sx + 11, sy + 9, 3, 4, TURTLE_PAL.SKIN_SHADE);
  } else if (legs === "paddleB") {
    g.rect(sx + 1, sy + 9, 3, 3, TURTLE_PAL.SKIN);
    g.rect(sx + 5, sy + 9, 3, 4, TURTLE_PAL.SKIN_SHADE);
    g.rect(sx + 9, sy + 9, 3, 4, TURTLE_PAL.SKIN);
    g.rect(sx + 11, sy + 9, 3, 3, TURTLE_PAL.SKIN_SHADE);
  } else if (legs === "flailA") {
    g.rect(sx - 1, sy + 8, 3, 3, TURTLE_PAL.SKIN);
    g.rect(sx + 11, sy + 9, 3, 3, TURTLE_PAL.SKIN);
  } else if (legs === "flailB") {
    g.rect(sx + 1, sy + 9, 3, 3, TURTLE_PAL.SKIN);
    g.rect(sx + 12, sy + 8, 3, 3, TURTLE_PAL.SKIN);
  }

  // Head drawn before shell when tucked partially, or alongside shell cleanly
  if (tucked) {
    // Tiny sleepy head peeking cozily out the front of the shell!
    drawTurtleShell(g, sx, sy);
    g.roundedRect(sx + 12, sy + 4, 5, 5, TURTLE_PAL.SKIN);
    g.rect(sx + 14, sy + 6, 2, 1, TURTLE_PAL.INK);
    g.px(sx + 13, sy + 7, TURTLE_PAL.BLUSH);
  } else {
    drawTurtleHead(g, sx + 16 + headDx, sy + 5 + headDy, { eye, mouth });
    drawTurtleShell(g, sx, sy);
  }

  g.outline(TURTLE_PAL.OUTLINE);
  drawSparkles(g, sparkles);
  if (showShadow) g.shadow(15, ART_BASELINE_Y, shadowW);
  return g;
}

// ============================================================================
// CHARACTER 5: SIPUT (COZY SPIRAL-SHELL SNAIL) — Simple Chunky 32x32
// ============================================================================

function drawSnailShell(g, cx, cy, leanX = 0) {
  // Large chunky round terracotta spiral shell (13x12 art-px)
  const sx = cx - 6 + leanX;
  const sy = cy - 6;
  g.roundedRect(sx + 1, sy, 11, 12, SNAIL_PAL.SHELL);
  g.roundedRect(sx, sy + 1, 13, 10, SNAIL_PAL.SHELL);

  // Soft warm highlight on top-left curve
  g.rect(sx + 3, sy + 1, 4, 1, SNAIL_PAL.SHELL_LIGHT);
  g.px(sx + 2, sy + 2, SNAIL_PAL.SHELL_LIGHT);

  // Crisp, unmistakable pixel spiral swirl!
  // Outer curve
  g.rect(sx + 3, sy + 2, 6, 1, SNAIL_PAL.SHELL_SPIRAL);
  g.rect(sx + 9, sy + 3, 1, 5, SNAIL_PAL.SHELL_SPIRAL);
  g.rect(sx + 3, sy + 8, 6, 1, SNAIL_PAL.SHELL_SPIRAL);
  g.rect(sx + 2, sy + 4, 1, 4, SNAIL_PAL.SHELL_SPIRAL);
  // Inner coil
  g.rect(sx + 4, sy + 4, 3, 1, SNAIL_PAL.SHELL_SPIRAL);
  g.rect(sx + 7, sy + 5, 1, 2, SNAIL_PAL.SHELL_SPIRAL);
  g.rect(sx + 5, sy + 6, 2, 1, SNAIL_PAL.SHELL_SPIRAL);
}

function drawSnail(opts = {}) {
  const {
    dy = 0,
    shellDx = 0,
    shellDy = 0,
    headDx = 0,
    headDy = 0,
    stalkDx = 0,
    stalkDy = 0,
    eye = "open", // "open" | "blink" | "happy" | "wide" | "sleep"
    mouth = "smile",
    wave = 0, // gliding foot wave 0..2
    tucked = false,
    dangle = 0, // 0 = normal, -1/1 = dangling body wiggle
    grounded = true,
    showShadow = true,
    shadowW = 10,
    sparkles = [],
  } = opts;

  const g = new ArtGrid();
  const baseY = grounded ? ART_BASELINE_Y : 27 + dy;

  if (tucked) {
    // Cozy sleeping snail tucked snugly inside its spiral shell!
    g.rect(9, baseY - 2, 14, 2, SNAIL_PAL.BODY_SHADE);
    g.rect(10, baseY - 3, 12, 2, SNAIL_PAL.BODY);
    drawSnailShell(g, 15, baseY - 8 + shellDy, 0);
    // Tiny sleepy head & droopy antennae tucked right at front opening
    g.roundedRect(20, baseY - 6, 5, 5, SNAIL_PAL.BODY);
    g.rect(22, baseY - 4, 2, 1, SNAIL_PAL.INK);
    g.px(21, baseY - 3, SNAIL_PAL.BLUSH);
    g.outline(SNAIL_PAL.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 9);
    return g;
  }

  if (dangle !== 0) {
    // Picked up by shell! Soft snail body dangles & wiggles cleanly beneath!
    drawSnailShell(g, 14, 13, 0);
    g.roundedRect(12 + dangle, 19, 8, 7, SNAIL_PAL.BODY);
    g.rect(10 + dangle, 24, 5, 2, SNAIL_PAL.BODY_SHADE);
    // Head leaning cleanly forward-right (clear of shell!) with wide surprised eyestalks
    const hx = 21 + dangle;
    const hy = 22;
    g.roundedRect(hx - 2, hy - 2, 6, 6, SNAIL_PAL.BODY);
    // Eyestalks clear of shell edge
    g.rect(hx, hy - 6, 1, 4, SNAIL_PAL.BODY_SHADE);
    g.rect(hx - 1, hy - 8, 2, 2, SNAIL_PAL.BODY);
    g.px(hx, hy - 8, SNAIL_PAL.INK);
    g.rect(hx + 3, hy - 6, 1, 4, SNAIL_PAL.BODY);
    g.rect(hx + 3, hy - 8, 2, 2, SNAIL_PAL.BODY);
    g.px(hx + 4, hy - 8, SNAIL_PAL.INK);
    // Surprised face
    g.px(hx, hy + 1, SNAIL_PAL.BLUSH);
    g.rect(hx + 1, hy + 1, 2, 2, SNAIL_PAL.INK);

    g.outline(SNAIL_PAL.OUTLINE);
    return g;
  }

  // Smooth gliding snail foot (flush on baseY - 1!)
  const footY = baseY - 4;
  // Soft tail tapering left
  g.rect(5 + wave, footY + 2, 4, 2, SNAIL_PAL.BODY);
  g.rect(7, footY + 1, 16, 3, SNAIL_PAL.BODY);
  // Subtle underside foot shade (gives gentle wave motion during walk!)
  g.rect(7 + wave, footY + 3, 15 - wave, 1, SNAIL_PAL.BODY_SHADE);

  // Cute upright rounded snail head on right
  const hx = 22 + headDx;
  const hy = footY - 2 + headDy;
  g.roundedRect(hx - 3, hy - 2, 7, 6, SNAIL_PAL.BODY);

  // Two iconic tall eyestalks!
  const stTopY = hy - 7 + stalkDy;
  // Far stalk (slightly left-behind)
  g.rect(hx - 1, stTopY + 2, 1, 4, SNAIL_PAL.BODY_SHADE);
  g.rect(hx - 2 + stalkDx, stTopY, 2, 2, SNAIL_PAL.BODY);
  // Near stalk (slightly forward)
  g.rect(hx + 2, stTopY + 2, 1, 4, SNAIL_PAL.BODY);
  g.rect(hx + 2 + stalkDx, stTopY, 2, 2, SNAIL_PAL.BODY);

  // Crisp expressive eyes right on the rounded stalk tips!
  if (eye === "open") {
    g.px(hx - 1 + stalkDx, stTopY, SNAIL_PAL.INK);
    g.px(hx + 3 + stalkDx, stTopY, SNAIL_PAL.INK);
  } else if (eye === "wide") {
    g.rect(hx - 2 + stalkDx, stTopY, 2, 2, SNAIL_PAL.INK);
    g.px(hx - 2 + stalkDx, stTopY, SNAIL_PAL.BODY);
    g.rect(hx + 2 + stalkDx, stTopY, 2, 2, SNAIL_PAL.INK);
    g.px(hx + 2 + stalkDx, stTopY, SNAIL_PAL.BODY);
  } else if (eye === "blink" || eye === "sleep") {
    g.rect(hx - 2 + stalkDx, stTopY + 1, 2, 1, SNAIL_PAL.INK);
    g.rect(hx + 2 + stalkDx, stTopY + 1, 2, 1, SNAIL_PAL.INK);
  } else if (eye === "happy") {
    g.px(hx - 2 + stalkDx, stTopY + 1, SNAIL_PAL.INK);
    g.px(hx - 1 + stalkDx, stTopY, SNAIL_PAL.INK);
    g.px(hx + 2 + stalkDx, stTopY, SNAIL_PAL.INK);
    g.px(hx + 3 + stalkDx, stTopY + 1, SNAIL_PAL.INK);
  }

  // Cute rosy cheek + cozy tiny smile on the lower head
  g.px(hx, hy + 1, SNAIL_PAL.BLUSH);
  if (mouth === "smile") {
    g.rect(hx + 1, hy + 2, 2, 1, SNAIL_PAL.OUTLINE);
  } else if (mouth === "open") {
    g.rect(hx + 1, hy + 1, 2, 2, SNAIL_PAL.OUTLINE);
    g.px(hx + 2, hy + 2, SNAIL_PAL.BLUSH);
  } else if (mouth === "surprised") {
    g.rect(hx + 1, hy + 1, 2, 2, SNAIL_PAL.INK);
  }

  // Iconic spiral shell perched proudly on back!
  drawSnailShell(g, 14 + shellDx, footY - 4 + shellDy, 0);

  g.outline(SNAIL_PAL.OUTLINE);
  drawSparkles(g, sparkles);
  if (showShadow) g.shadow(16, ART_BASELINE_Y, shadowW);
  return g;
}

// ============================================================================
// CHARACTER 6: LANDAK (COZY CHIBI HEDGEHOG) — Simple Chunky 32x32
// ============================================================================

function drawHedgehogFront(opts = {}) {
  const {
    cx = 16,
    dy = 0,
    headDy = 0,
    eye = "open",
    mouth = "smile",
    paws = "rest", // "rest" | "up" | "out" | "waveL" | "waveR" | "tuck"
    legs = "stand", // "stand" | "squat" | "tuck" | "dangleL" | "dangleR" | "flailA" | "flailB"
    puff = 0, // extra quill puff on sit/jump
    showShadow = true,
    shadowW = 7,
    sparkles = [],
  } = opts;

  const g = new ArtGrid();
  const by = 18 + dy;

  // 1. Iconic spiky hedgehog quill halo / cape behind the creamy face & tummy!
  g.roundedRect(cx - 8 - puff, by - 5 + headDy, 16 + puff * 2, 13, HEDGEHOG_PAL.QUILL);

  // Chunky unmistakable pixel spikes sticking out along top and sides!
  // Top spikes
  g.rect(cx - 6, by - 7 + headDy, 2, 2, HEDGEHOG_PAL.QUILL);
  g.rect(cx - 2, by - 8 + headDy, 2, 3, HEDGEHOG_PAL.QUILL);
  g.rect(cx + 1, by - 8 + headDy, 2, 3, HEDGEHOG_PAL.QUILL);
  g.rect(cx + 5, by - 7 + headDy, 2, 2, HEDGEHOG_PAL.QUILL);
  // Side spikes
  g.rect(cx - 10 - puff, by - 3 + headDy, 2, 2, HEDGEHOG_PAL.QUILL);
  g.rect(cx - 10 - puff, by + 1 + headDy, 2, 2, HEDGEHOG_PAL.QUILL);
  g.rect(cx - 9 - puff, by + 5 + headDy, 2, 2, HEDGEHOG_PAL.QUILL);
  g.rect(cx + 8 + puff, by - 3 + headDy, 2, 2, HEDGEHOG_PAL.QUILL);
  g.rect(cx + 8 + puff, by + 1 + headDy, 2, 2, HEDGEHOG_PAL.QUILL);
  g.rect(cx + 7 + puff, by + 5 + headDy, 2, 2, HEDGEHOG_PAL.QUILL);

  // Cozy light banded hedgehog quill speckles + darker shadow stripes
  g.px(cx - 5, by - 6 + headDy, HEDGEHOG_PAL.QUILL_TIP);
  g.px(cx - 1, by - 7 + headDy, HEDGEHOG_PAL.QUILL_TIP);
  g.px(cx + 2, by - 7 + headDy, HEDGEHOG_PAL.QUILL_TIP);
  g.px(cx + 5, by - 6 + headDy, HEDGEHOG_PAL.QUILL_TIP);
  g.px(cx - 9 - puff, by - 2 + headDy, HEDGEHOG_PAL.QUILL_TIP);
  g.px(cx + 8 + puff, by - 2 + headDy, HEDGEHOG_PAL.QUILL_TIP);
  g.px(cx - 7, by - 4 + headDy, HEDGEHOG_PAL.QUILL_DARK);
  g.px(cx + 6, by - 4 + headDy, HEDGEHOG_PAL.QUILL_DARK);
  g.px(cx - 8, by + 3 + headDy, HEDGEHOG_PAL.QUILL_DARK);
  g.px(cx + 7, by + 3 + headDy, HEDGEHOG_PAL.QUILL_DARK);

  // 2. Cute little round hedgehog ears peeking right between quills and face
  g.roundedRect(cx - 7, by - 3 + headDy, 3, 3, HEDGEHOG_PAL.QUILL);
  g.px(cx - 6, by - 2 + headDy, HEDGEHOG_PAL.PAW);
  g.roundedRect(cx + 4, by - 3 + headDy, 3, 3, HEDGEHOG_PAL.QUILL);
  g.px(cx + 5, by - 2 + headDy, HEDGEHOG_PAL.PAW);

  // 3. Soft creamy-vanilla round face + chubby tummy!
  g.roundedRect(cx - 6, by - 2 + headDy, 12, 11, HEDGEHOG_PAL.FACE);
  // Subtle rounded chin/belly separation
  g.rect(cx - 5, by + 8, 10, 2, HEDGEHOG_PAL.FACE);

  // 4. Tiny dusty-peach hedgehog legs (resting flush on ART_BASELINE_Y - 1 = 29!)
  if (legs === "stand") {
    const ly = Math.min(28 + dy, ART_BASELINE_Y - 2);
    g.rect(cx - 5, ly, 3, 2, HEDGEHOG_PAL.PAW);
    g.rect(cx + 2, ly, 3, 2, HEDGEHOG_PAL.PAW);
  } else if (legs === "squat") {
    g.rect(cx - 6, ART_BASELINE_Y - 2, 4, 2, HEDGEHOG_PAL.PAW);
    g.rect(cx + 2, ART_BASELINE_Y - 2, 4, 2, HEDGEHOG_PAL.PAW);
  } else if (legs === "tuck") {
    g.rect(cx - 4, by + 9, 3, 2, HEDGEHOG_PAL.PAW);
    g.rect(cx + 1, by + 9, 3, 2, HEDGEHOG_PAL.PAW);
  } else if (legs === "dangleL") {
    g.rect(cx - 5, by + 9, 3, 3, HEDGEHOG_PAL.PAW);
    g.rect(cx + 2, by + 9, 3, 2, HEDGEHOG_PAL.PAW);
  } else if (legs === "dangleR") {
    g.rect(cx - 5, by + 9, 3, 2, HEDGEHOG_PAL.PAW);
    g.rect(cx + 2, by + 9, 3, 3, HEDGEHOG_PAL.PAW);
  } else if (legs === "flailA") {
    g.rect(cx - 6, by + 8, 3, 3, HEDGEHOG_PAL.PAW);
    g.rect(cx + 3, by + 9, 3, 2, HEDGEHOG_PAL.PAW);
  } else if (legs === "flailB") {
    g.rect(cx - 5, by + 9, 3, 2, HEDGEHOG_PAL.PAW);
    g.rect(cx + 3, by + 8, 3, 3, HEDGEHOG_PAL.PAW);
  }

  // 5. Cute little front paws on tummy or waving!
  if (paws === "rest") {
    g.rect(cx - 5, by + 5, 2, 2, HEDGEHOG_PAL.PAW);
    g.rect(cx + 3, by + 5, 2, 2, HEDGEHOG_PAL.PAW);
  } else if (paws === "up") {
    g.rect(cx - 7, by + 1, 2, 3, HEDGEHOG_PAL.PAW);
    g.rect(cx + 5, by + 1, 2, 3, HEDGEHOG_PAL.PAW);
  } else if (paws === "out") {
    g.rect(cx - 8, by + 4, 3, 2, HEDGEHOG_PAL.PAW);
    g.rect(cx + 5, by + 4, 3, 2, HEDGEHOG_PAL.PAW);
  } else if (paws === "waveL") {
    g.rect(cx - 7, by + 1, 2, 3, HEDGEHOG_PAL.PAW);
    g.rect(cx + 3, by + 5, 2, 2, HEDGEHOG_PAL.PAW);
  } else if (paws === "waveR") {
    g.rect(cx - 5, by + 5, 2, 2, HEDGEHOG_PAL.PAW);
    g.rect(cx + 5, by + 1, 2, 3, HEDGEHOG_PAL.PAW);
  } else if (paws === "tuck") {
    g.rect(cx - 3, by + 6, 2, 2, HEDGEHOG_PAL.PAW);
    g.rect(cx + 1, by + 6, 2, 2, HEDGEHOG_PAL.PAW);
  }

  // 6. Super cute hedgehog eyes, tiny dark button nose & rosy cheeks!
  const fy = by + 1 + headDy;
  if (eye === "open") {
    g.rect(cx - 4, fy - 1, 1, 2, HEDGEHOG_PAL.INK);
    g.rect(cx + 3, fy - 1, 1, 2, HEDGEHOG_PAL.INK);
  } else if (eye === "wide") {
    g.rect(cx - 4, fy - 1, 2, 2, HEDGEHOG_PAL.INK);
    g.px(cx - 4, fy - 1, HEDGEHOG_PAL.FACE);
    g.rect(cx + 2, fy - 1, 2, 2, HEDGEHOG_PAL.INK);
    g.px(cx + 2, fy - 1, HEDGEHOG_PAL.FACE);
  } else if (eye === "blink") {
    g.rect(cx - 4, fy, 2, 1, HEDGEHOG_PAL.INK);
    g.rect(cx + 2, fy, 2, 1, HEDGEHOG_PAL.INK);
  } else if (eye === "happy") {
    g.px(cx - 4, fy, HEDGEHOG_PAL.INK);
    g.px(cx - 3, fy - 1, HEDGEHOG_PAL.INK);
    g.px(cx - 2, fy, HEDGEHOG_PAL.INK);
    g.px(cx + 1, fy, HEDGEHOG_PAL.INK);
    g.px(cx + 2, fy - 1, HEDGEHOG_PAL.INK);
    g.px(cx + 3, fy, HEDGEHOG_PAL.INK);
  }

  // Rosy cheeks
  g.px(cx - 5, fy + 1, HEDGEHOG_PAL.BLUSH);
  g.px(cx + 4, fy + 1, HEDGEHOG_PAL.BLUSH);

  // Cute tiny dark button nose + happy smile (cleanly separated so it reads sweet & cozy!)
  g.rect(cx - 1, fy + 1, 2, 1, HEDGEHOG_PAL.INK);
  if (mouth === "smile") {
    g.rect(cx - 1, fy + 3, 2, 1, HEDGEHOG_PAL.OUTLINE);
  } else if (mouth === "open") {
    g.rect(cx - 1, fy + 3, 2, 2, HEDGEHOG_PAL.OUTLINE);
    g.px(cx, fy + 4, HEDGEHOG_PAL.BLUSH);
  } else if (mouth === "surprised") {
    g.rect(cx - 1, fy + 3, 2, 2, HEDGEHOG_PAL.INK);
  }

  g.outline(HEDGEHOG_PAL.OUTLINE);
  drawSparkles(g, sparkles);
  if (showShadow) g.shadow(cx, ART_BASELINE_Y, shadowW);
  return g;
}

function drawHedgehogWalkFrame(frame) {
  // Adorable 6-frame side-profile scuttling hedgehog with spiky back & pointed cream snout!
  const steps = [
    { bob: 0, fl: 2, bl: -2, ffl: -1, fbl: 1 },
    { bob: 1, fl: 1, bl: -1, ffl: 0, fbl: 0 },
    { bob: 0, fl: -1, bl: 1, ffl: 1, fbl: -1 },
    { bob: 0, fl: -2, bl: 2, ffl: 2, fbl: -2 },
    { bob: 1, fl: -1, bl: 1, ffl: 0, fbl: 0 },
    { bob: 0, fl: 1, bl: -1, ffl: -1, fbl: 1 },
  ][frame];

  const g = new ArtGrid();
  const by = 18 + steps.bob;

  // Far tiny legs (darker)
  g.rect(10 + steps.fbl, ART_BASELINE_Y - 2, 2, 2, HEDGEHOG_PAL.QUILL_DARK);
  g.rect(19 + steps.ffl, ART_BASELINE_Y - 2, 2, 2, HEDGEHOG_PAL.QUILL_DARK);

  // Near tiny peach scuttling legs
  g.rect(8 + steps.bl, ART_BASELINE_Y - 2, 3, 2, HEDGEHOG_PAL.PAW);
  g.rect(17 + steps.fl, ART_BASELINE_Y - 2, 3, 2, HEDGEHOG_PAL.PAW);

  // Plump lower cream tummy + gently sloped cute pointed snout extending right!
  g.roundedRect(7, by + 4, 15, 6, HEDGEHOG_PAL.FACE);
  g.rect(19, by + 3, 6, 5, HEDGEHOG_PAL.FACE);
  g.rect(19, by + 2, 4, 1, HEDGEHOG_PAL.FACE);
  g.rect(24, by + 4, 2, 3, HEDGEHOG_PAL.FACE);
  g.px(25, by + 4, HEDGEHOG_PAL.INK); // tiny button nose at tip!
  g.px(23, by + 7, HEDGEHOG_PAL.OUTLINE); // smile

  // Spiky brown quill mantle covering the whole dome back!
  g.roundedRect(6, by - 1, 14, 9, HEDGEHOG_PAL.QUILL);
  // Spikes along top & back
  g.rect(5, by + 2, 2, 2, HEDGEHOG_PAL.QUILL);
  g.rect(6, by - 2, 2, 2, HEDGEHOG_PAL.QUILL);
  g.rect(9, by - 3, 2, 3, HEDGEHOG_PAL.QUILL);
  g.rect(13, by - 3, 2, 3, HEDGEHOG_PAL.QUILL);
  g.rect(17, by - 2, 2, 2, HEDGEHOG_PAL.QUILL);

  // Banded quill texture flecks
  g.px(7, by - 1, HEDGEHOG_PAL.QUILL_TIP);
  g.px(10, by - 2, HEDGEHOG_PAL.QUILL_TIP);
  g.px(14, by - 2, HEDGEHOG_PAL.QUILL_TIP);
  g.px(17, by - 1, HEDGEHOG_PAL.QUILL_TIP);
  g.px(9, by + 2, HEDGEHOG_PAL.QUILL_DARK);
  g.px(13, by + 2, HEDGEHOG_PAL.QUILL_DARK);
  g.px(11, by + 5, HEDGEHOG_PAL.QUILL_DARK);

  // Cute little side ear + eye + rosy cheek!
  g.rect(18, by + 1, 2, 3, HEDGEHOG_PAL.QUILL);
  g.px(19, by + 2, HEDGEHOG_PAL.PAW);
  g.rect(21, by + 3, 1, 2, HEDGEHOG_PAL.INK);
  g.px(20, by + 5, HEDGEHOG_PAL.BLUSH);

  g.outline(HEDGEHOG_PAL.OUTLINE);
  g.shadow(15, ART_BASELINE_Y, 9);
  return g;
}

function drawHedgehogSleepFrame(frame) {
  // Curled into an ultra-cozy spiky hedgehog puffball!
  const breath = [0, 0, 1, 1, 0, 0][frame];
  const g = new ArtGrid();
  const sy = 19 - breath;

  // Round spiky ball resting flush on ART_BASELINE_Y - 1 = 29
  g.roundedRect(7, sy, 16, 11 + breath, HEDGEHOG_PAL.QUILL);
  // Little top & left spikes around the sleeping ball
  g.rect(6, sy + 4, 2, 2, HEDGEHOG_PAL.QUILL);
  g.rect(8, sy - 2, 2, 2, HEDGEHOG_PAL.QUILL);
  g.rect(12, sy - 2, 2, 2, HEDGEHOG_PAL.QUILL);
  g.rect(16, sy - 2, 2, 2, HEDGEHOG_PAL.QUILL);
  g.px(9, sy - 1, HEDGEHOG_PAL.QUILL_TIP);
  g.px(13, sy - 1, HEDGEHOG_PAL.QUILL_TIP);
  g.px(17, sy - 1, HEDGEHOG_PAL.QUILL_TIP);
  g.px(10, sy + 3, HEDGEHOG_PAL.QUILL_DARK);
  g.px(14, sy + 4, HEDGEHOG_PAL.QUILL_DARK);

  // Cozy creamy face tucked on right side of puffball
  g.roundedRect(17, sy + 3, 7, 7 + breath, HEDGEHOG_PAL.FACE);
  g.px(24, sy + 6, HEDGEHOG_PAL.INK); // button nose
  g.rect(19, sy + 5, 2, 1, HEDGEHOG_PAL.INK); // peaceful closed eye
  g.px(18, sy + 7, HEDGEHOG_PAL.BLUSH);
  // Tucked tiny peach paw
  g.rect(18, ART_BASELINE_Y - 2, 3, 2, HEDGEHOG_PAL.PAW);

  g.outline(HEDGEHOG_PAL.OUTLINE);
  g.shadow(15, ART_BASELINE_Y, 10);
  return g;
}

// ============================================================================
// PNG Encoder, Validator & Sheet Builder
// ============================================================================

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
        out[di] = u.data[si];
        out[di + 1] = u.data[si + 1];
        out[di + 2] = u.data[si + 2];
        out[di + 3] = u.data[si + 3];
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
        const hex =
          "#" +
          [f.data[i], f.data[i + 1], f.data[i + 2]]
            .map((v) => v.toString(16).padStart(2, "0"))
            .join("")
            .toUpperCase();
        if (!allowed.has(hex)) issues.push(`${label}[${idx}]: off-palette ${hex}`);
        if (x < minX) minX = x;
        if (x > maxX) maxX = x;
        if (y < minY) minY = y;
        if (y > maxY) maxY = y;
        if (y > fMaxY) fMaxY = y;
      }
    }
    if (!isOverlay && !allowAirborne && Math.abs(fMaxY - (BASELINE_Y + 1)) > 2) {
      issues.push(`${label}[${idx}]: baseline drift maxY=${fMaxY} (expected ${BASELINE_Y + 1})`);
    }
  });

  if (issues.length > 0) throw new Error(`Validation failed:\n${issues.join("\n")}`);
  return {
    label,
    frameCount: frames64.length,
    bounds: { x: minX, y: minY, width: maxX - minX + 1, height: maxY - minY + 1 },
  };
}

function buildCharacter(folderName, masterFileName, palette, anims) {
  const root = path.join(ASSETS_BASE, folderName);
  const master64 = anims.master.upscale(EXPORT_SCALE);
  validateAndMeasure(`${folderName}/master`, [master64], palette);
  writePng(path.join(root, "master", masterFileName), FRAME_SIZE, FRAME_SIZE, master64.data);

  const summary = [];
  for (const s of anims.sheets) {
    const sheet = composeSheet64(s.art);
    const v = validateAndMeasure(`${folderName}/${s.dir}`, sheet.frames64, palette, {
      allowAirborne: Boolean(s.allowAirborne),
    });
    summary.push(v);
    writePng(path.join(root, s.dir, s.file), sheet.width, sheet.height, sheet.data);
  }
  const zzz = composeSheet64(anims.zzz);
  validateAndMeasure(`${folderName}/zzz`, zzz.frames64, palette, { isOverlay: true });
  writePng(path.join(root, "sleep", "zzz-overlay.png"), zzz.width, zzz.height, zzz.data);
  return summary;
}

// --- Build Kura-kura (Turtle) ---
const turtleAnims = {
  master: drawTurtleSide({ sy: 17 }),
  zzz: Array.from({ length: 3 }, (_, i) => drawZzzFrame(i, 22, 13)),
  sheets: [
    {
      dir: "idle",
      file: "idle-sheet.png",
      art: [
        drawTurtleSide({ sy: 17, headDx: 0, headDy: 0, eye: "open" }),
        drawTurtleSide({ sy: 17, headDx: 1, headDy: -1, eye: "open" }),
        drawTurtleSide({ sy: 17, headDx: 1, headDy: -1, eye: "open" }),
        drawTurtleSide({ sy: 17, headDx: 0, headDy: 0, eye: "open" }),
        drawTurtleSide({ sy: 17, headDx: 0, headDy: 0, eye: "blink" }),
        drawTurtleSide({ sy: 17, headDx: 0, headDy: 0, eye: "open" }),
      ],
    },
    {
      dir: "walk",
      file: "walk-sheet.png",
      art: Array.from({ length: 6 }, (_, i) =>
        drawTurtleSide({
          sy: 17 + (i % 3 === 1 ? 1 : 0),
          headDx: i === 2 || i === 3 ? 1 : 0,
          legs: "walk",
          walkStep: i,
        })
      ),
    },
    {
      dir: "sit",
      file: "sit-sheet.png",
      art: [
        drawTurtleSide({ sy: 17, legs: "stand" }),
        drawTurtleSide({ sy: 19, legs: "squat", headDx: -1 }),
        drawTurtleSide({ sy: 20, legs: "tuck", headDx: -1, headDy: 0, eye: "open" }),
        drawTurtleSide({ sy: 20, legs: "tuck", headDx: -1, headDy: -1, eye: "open" }),
        drawTurtleSide({ sy: 20, legs: "tuck", headDx: -1, headDy: 0, eye: "blink" }),
        drawTurtleSide({ sy: 20, legs: "tuck", headDx: -1, headDy: 0, eye: "open" }),
      ],
    },
    {
      dir: "sleep",
      file: "sleep-sheet.png",
      art: [
        drawTurtleSide({ sy: 20, legs: "tuck", tucked: true }),
        drawTurtleSide({ sy: 20, legs: "tuck", tucked: true }),
        drawTurtleSide({ sy: 19, legs: "tuck", tucked: true }),
        drawTurtleSide({ sy: 19, legs: "tuck", tucked: true }),
        drawTurtleSide({ sy: 20, legs: "tuck", tucked: true }),
        drawTurtleSide({ sy: 20, legs: "tuck", tucked: true }),
      ],
    },
    {
      dir: "jump",
      file: "jump-sheet.png",
      allowAirborne: true,
      art: [
        drawTurtleSide({ sy: 19, legs: "squat", shadowW: 10 }),
        drawTurtleSide({ sy: 14, legs: "stand", eye: "wide", mouth: "open", shadowW: 7 }),
        drawTurtleSide({ sy: 11, legs: "tuck", headDy: -1, eye: "happy", mouth: "open", shadowW: 5 }),
        drawTurtleSide({ sy: 14, legs: "tuck", eye: "open", shadowW: 7 }),
        drawTurtleSide({ sy: 19, legs: "squat", eye: "blink", shadowW: 10 }),
        drawTurtleSide({ sy: 17, legs: "stand", shadowW: 9 }),
      ],
    },
    {
      dir: "happy",
      file: "happy-sheet.png",
      allowAirborne: true,
      art: [
        drawTurtleSide({ sy: 18, legs: "squat", headDy: -1, eye: "happy", mouth: "open", sparkles: [{ x: 6, y: 10, cross: false }] }),
        drawTurtleSide({ sy: 15, legs: "tuck", headDx: 1, headDy: -2, eye: "happy", mouth: "open", shadowW: 7, sparkles: [{ x: 6, y: 9, cross: true }, { x: 26, y: 11, cross: false }] }),
        drawTurtleSide({ sy: 16, legs: "tuck", headDx: 1, headDy: -1, eye: "happy", mouth: "open", shadowW: 7, sparkles: [{ x: 26, y: 9, cross: true }] }),
        drawTurtleSide({ sy: 18, legs: "squat", eye: "happy", mouth: "smile", sparkles: [{ x: 7, y: 11, cross: false }] }),
        drawTurtleSide({ sy: 15, legs: "tuck", headDy: -2, eye: "happy", mouth: "open", shadowW: 7, sparkles: [{ x: 6, y: 9, cross: true }] }),
        drawTurtleSide({ sy: 17, legs: "stand", eye: "happy", mouth: "smile", sparkles: [{ x: 25, y: 10, cross: false }] }),
      ],
    },
    {
      dir: "drag",
      file: "drag-sheet.png",
      allowAirborne: true,
      art: [
        drawTurtleSide({ sy: 14, legs: "paddleA", eye: "wide", mouth: "surprised", showShadow: false }),
        drawTurtleSide({ sy: 14, legs: "paddleB", headDy: -1, eye: "wide", mouth: "surprised", showShadow: false }),
        drawTurtleSide({ sy: 14, legs: "paddleA", eye: "open", mouth: "surprised", showShadow: false }),
        drawTurtleSide({ sy: 14, legs: "paddleB", headDy: -1, eye: "wide", mouth: "surprised", showShadow: false }),
      ],
    },
    {
      dir: "fall",
      file: "fall-sheet.png",
      allowAirborne: true,
      art: [
        drawTurtleSide({ sy: 14, legs: "flailA", eye: "wide", mouth: "surprised", showShadow: false }),
        drawTurtleSide({ sy: 14, legs: "flailB", eye: "wide", mouth: "surprised", showShadow: false }),
      ],
    },
  ],
};

// --- Build Siput (Snail) ---
const snailAnims = {
  master: drawSnail({}),
  zzz: Array.from({ length: 3 }, (_, i) => drawZzzFrame(i, 23, 12)),
  sheets: [
    {
      dir: "idle",
      file: "idle-sheet.png",
      art: [
        drawSnail({ stalkDx: 0, stalkDy: 0, eye: "open" }),
        drawSnail({ stalkDx: 0, stalkDy: -1, eye: "open" }),
        drawSnail({ stalkDx: 1, stalkDy: -1, eye: "open" }),
        drawSnail({ stalkDx: 0, stalkDy: 0, eye: "open" }),
        drawSnail({ stalkDx: 0, stalkDy: 0, eye: "blink" }),
        drawSnail({ stalkDx: 0, stalkDy: 0, eye: "open" }),
      ],
    },
    {
      dir: "walk",
      file: "walk-sheet.png",
      art: [
        drawSnail({ wave: 0, shellDx: 0, shellDy: 0, stalkDx: 0 }),
        drawSnail({ wave: 1, shellDx: 1, shellDy: -1, stalkDx: 1, headDx: 1 }),
        drawSnail({ wave: 2, shellDx: 1, shellDy: -1, stalkDx: 1, headDx: 1 }),
        drawSnail({ wave: 1, shellDx: 0, shellDy: 0, stalkDx: 0, headDx: 0 }),
        drawSnail({ wave: 0, shellDx: 0, shellDy: 0, stalkDx: 0, stalkDy: -1 }),
        drawSnail({ wave: 1, shellDx: 0, shellDy: 0, stalkDx: 0 }),
      ],
    },
    {
      dir: "sit",
      file: "sit-sheet.png",
      art: [
        drawSnail({}),
        drawSnail({ shellDy: 1, headDy: 1, stalkDy: 1 }),
        drawSnail({ shellDy: 1, headDy: 1, stalkDy: 1, eye: "open" }),
        drawSnail({ shellDy: 1, headDy: 1, stalkDx: 1, stalkDy: 1, eye: "open" }),
        drawSnail({ shellDy: 1, headDy: 1, stalkDy: 1, eye: "blink" }),
        drawSnail({ shellDy: 1, headDy: 1, stalkDy: 1, eye: "open" }),
      ],
    },
    {
      dir: "sleep",
      file: "sleep-sheet.png",
      art: [
        drawSnail({ tucked: true, shellDy: 0 }),
        drawSnail({ tucked: true, shellDy: 0 }),
        drawSnail({ tucked: true, shellDy: -1 }),
        drawSnail({ tucked: true, shellDy: -1 }),
        drawSnail({ tucked: true, shellDy: 0 }),
        drawSnail({ tucked: true, shellDy: 0 }),
      ],
    },
    {
      dir: "jump",
      file: "jump-sheet.png",
      allowAirborne: true,
      art: [
        drawSnail({ shellDy: 1, headDy: 1, stalkDy: 1, shadowW: 11 }),
        drawSnail({ dy: -3, grounded: false, eye: "wide", mouth: "open", shadowW: 7 }),
        drawSnail({ dy: -6, grounded: false, stalkDy: -1, eye: "happy", mouth: "open", shadowW: 5 }),
        drawSnail({ dy: -3, grounded: false, eye: "open", shadowW: 7 }),
        drawSnail({ shellDy: 1, headDy: 1, stalkDy: 1, eye: "blink", shadowW: 11 }),
        drawSnail({ shadowW: 10 }),
      ],
    },
    {
      dir: "happy",
      file: "happy-sheet.png",
      allowAirborne: true,
      art: [
        drawSnail({ shellDy: 1, eye: "happy", mouth: "open", stalkDx: -1, sparkles: [{ x: 6, y: 10, cross: false }] }),
        drawSnail({ dy: -2, grounded: false, eye: "happy", mouth: "open", stalkDy: -1, shadowW: 7, sparkles: [{ x: 6, y: 9, cross: true }, { x: 26, y: 10, cross: false }] }),
        drawSnail({ dy: -1, grounded: false, eye: "happy", mouth: "open", stalkDx: 1, shadowW: 8, sparkles: [{ x: 26, y: 9, cross: true }] }),
        drawSnail({ shellDy: 1, eye: "happy", mouth: "smile", sparkles: [{ x: 7, y: 11, cross: false }] }),
        drawSnail({ dy: -2, grounded: false, eye: "happy", mouth: "open", stalkDy: -1, shadowW: 7, sparkles: [{ x: 6, y: 9, cross: true }] }),
        drawSnail({ eye: "happy", mouth: "smile", sparkles: [{ x: 25, y: 10, cross: false }] }),
      ],
    },
    {
      dir: "drag",
      file: "drag-sheet.png",
      allowAirborne: true,
      art: [
        drawSnail({ dangle: -1 }),
        drawSnail({ dangle: 1 }),
        drawSnail({ dangle: -1 }),
        drawSnail({ dangle: 1 }),
      ],
    },
    {
      dir: "fall",
      file: "fall-sheet.png",
      allowAirborne: true,
      art: [
        drawSnail({ dy: -3, grounded: false, stalkDy: -1, eye: "wide", mouth: "surprised", showShadow: false }),
        drawSnail({ dy: -3, grounded: false, stalkDx: 1, stalkDy: -1, eye: "wide", mouth: "surprised", showShadow: false }),
      ],
    },
  ],
};

// --- Build Landak (Hedgehog) ---
const hedgehogAnims = {
  master: drawHedgehogFront({ dy: 0 }),
  zzz: Array.from({ length: 3 }, (_, i) => drawZzzFrame(i, 23, 12)),
  sheets: [
    {
      dir: "idle",
      file: "idle-sheet.png",
      art: [
        drawHedgehogFront({ dy: 0, headDy: 0, eye: "open" }),
        drawHedgehogFront({ dy: 0, headDy: -1, eye: "open" }),
        drawHedgehogFront({ dy: 0, headDy: -1, eye: "open" }),
        drawHedgehogFront({ dy: 0, headDy: 0, eye: "open" }),
        drawHedgehogFront({ dy: 0, headDy: 0, eye: "blink" }),
        drawHedgehogFront({ dy: 0, headDy: 0, eye: "open" }),
      ],
    },
    {
      dir: "walk",
      file: "walk-sheet.png",
      art: Array.from({ length: 6 }, (_, i) => drawHedgehogWalkFrame(i)),
    },
    {
      dir: "sit",
      file: "sit-sheet.png",
      art: [
        drawHedgehogFront({ dy: 0 }),
        drawHedgehogFront({ dy: 1, legs: "squat", puff: 1 }),
        drawHedgehogFront({ dy: 2, legs: "squat", paws: "tuck", puff: 1, eye: "open", shadowW: 8 }),
        drawHedgehogFront({ dy: 2, headDy: -1, legs: "squat", paws: "tuck", puff: 1, eye: "open", shadowW: 8 }),
        drawHedgehogFront({ dy: 2, legs: "squat", paws: "tuck", puff: 1, eye: "blink", shadowW: 8 }),
        drawHedgehogFront({ dy: 2, legs: "squat", paws: "tuck", puff: 1, eye: "open", shadowW: 8 }),
      ],
    },
    {
      dir: "sleep",
      file: "sleep-sheet.png",
      art: Array.from({ length: 6 }, (_, i) => drawHedgehogSleepFrame(i)),
    },
    {
      dir: "jump",
      file: "jump-sheet.png",
      allowAirborne: true,
      art: [
        drawHedgehogFront({ dy: 2, legs: "squat", puff: 1, shadowW: 9 }),
        drawHedgehogFront({ dy: -3, paws: "up", legs: "stand", eye: "wide", mouth: "open", shadowW: 6 }),
        drawHedgehogFront({ dy: -6, paws: "up", legs: "tuck", eye: "happy", mouth: "open", shadowW: 4 }),
        drawHedgehogFront({ dy: -3, paws: "out", legs: "tuck", shadowW: 6 }),
        drawHedgehogFront({ dy: 2, paws: "out", legs: "squat", puff: 1, eye: "blink", shadowW: 9 }),
        drawHedgehogFront({ dy: 0, paws: "rest", legs: "stand", shadowW: 7 }),
      ],
    },
    {
      dir: "happy",
      file: "happy-sheet.png",
      allowAirborne: true,
      art: [
        drawHedgehogFront({ dy: 1, paws: "waveL", legs: "squat", eye: "happy", mouth: "open", sparkles: [{ x: 6, y: 7, cross: false }] }),
        drawHedgehogFront({ dy: -2, paws: "up", legs: "tuck", eye: "happy", mouth: "open", shadowW: 5, sparkles: [{ x: 6, y: 6, cross: true }, { x: 26, y: 8, cross: false }] }),
        drawHedgehogFront({ dy: -1, paws: "waveR", legs: "tuck", eye: "happy", mouth: "open", shadowW: 6, sparkles: [{ x: 26, y: 6, cross: true }] }),
        drawHedgehogFront({ dy: 1, paws: "out", legs: "squat", eye: "happy", mouth: "smile", sparkles: [{ x: 7, y: 8, cross: false }] }),
        drawHedgehogFront({ dy: -2, paws: "waveL", legs: "tuck", eye: "happy", mouth: "open", shadowW: 5, sparkles: [{ x: 6, y: 6, cross: true }] }),
        drawHedgehogFront({ dy: 0, paws: "waveR", legs: "stand", eye: "happy", mouth: "smile", sparkles: [{ x: 26, y: 7, cross: false }] }),
      ],
    },
    {
      dir: "drag",
      file: "drag-sheet.png",
      allowAirborne: true,
      art: [
        drawHedgehogFront({ dy: -2, paws: "out", legs: "dangleL", eye: "wide", mouth: "surprised", showShadow: false }),
        drawHedgehogFront({ dy: -2, headDy: -1, paws: "up", legs: "dangleR", eye: "wide", mouth: "surprised", showShadow: false }),
        drawHedgehogFront({ dy: -2, paws: "out", legs: "dangleL", eye: "open", mouth: "surprised", showShadow: false }),
        drawHedgehogFront({ dy: -2, headDy: -1, paws: "up", legs: "dangleR", eye: "wide", mouth: "surprised", showShadow: false }),
      ],
    },
    {
      dir: "fall",
      file: "fall-sheet.png",
      allowAirborne: true,
      art: [
        drawHedgehogFront({ dy: -2, paws: "up", legs: "flailA", eye: "wide", mouth: "surprised", showShadow: false }),
        drawHedgehogFront({ dy: -2, paws: "out", legs: "flailB", eye: "wide", mouth: "surprised", showShadow: false }),
      ],
    },
  ],
};

const turtleReport = buildCharacter("turtles", "turtle-master.png", TURTLE_PAL, turtleAnims);
const snailReport = buildCharacter("snails", "snail-master.png", SNAIL_PAL, snailAnims);
const hedgeReport = buildCharacter("hedgehogs", "hedgehog-master.png", HEDGEHOG_PAL, hedgehogAnims);

console.log("=== Turtle, Snail & Hedgehog (32x32 -> 64x64) Validation PASSED ===");
for (const r of [...turtleReport, ...snailReport, ...hedgeReport]) {
  console.log(
    `${r.label.padEnd(20)} | frames=${r.frameCount} | bounds=(${r.bounds.x},${r.bounds.y},${r.bounds.width}x${r.bounds.height})`
  );
}

// Visual contact sheet preview (Master, Walk0, Walk3, Sit, Sleep+Zzz, JumpApex, Happy, Drag)
if (PREVIEW_OUT) {
  const ZOOM = 3;
  const CELL = FRAME_SIZE * ZOOM;
  const PAD = 6;
  const rows = [
    [
      turtleAnims.master,
      turtleAnims.sheets[1].art[0],
      turtleAnims.sheets[1].art[2],
      turtleAnims.sheets[2].art[2],
      (() => { const c = new ArtGrid(); c.blit(turtleAnims.sheets[3].art[2]); c.blit(turtleAnims.zzz[1]); return c; })(),
      turtleAnims.sheets[4].art[2],
      turtleAnims.sheets[5].art[1],
      turtleAnims.sheets[6].art[0],
    ],
    [
      snailAnims.master,
      snailAnims.sheets[1].art[0],
      snailAnims.sheets[1].art[2],
      snailAnims.sheets[2].art[2],
      (() => { const c = new ArtGrid(); c.blit(snailAnims.sheets[3].art[2]); c.blit(snailAnims.zzz[1]); return c; })(),
      snailAnims.sheets[4].art[2],
      snailAnims.sheets[5].art[1],
      snailAnims.sheets[6].art[0],
    ],
    [
      hedgehogAnims.master,
      hedgehogAnims.sheets[1].art[0],
      hedgehogAnims.sheets[1].art[3],
      hedgehogAnims.sheets[2].art[2],
      (() => { const c = new ArtGrid(); c.blit(hedgehogAnims.sheets[3].art[2]); c.blit(hedgehogAnims.zzz[1]); return c; })(),
      hedgehogAnims.sheets[4].art[2],
      hedgehogAnims.sheets[5].art[1],
      hedgehogAnims.sheets[6].art[0],
    ],
  ];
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
  console.log("Saved preview:", PREVIEW_OUT);
}
