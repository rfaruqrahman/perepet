import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const PROJECT_ROOT = path.resolve(__dirname, "..");
const ASSETS_BASE = path.join(PROJECT_ROOT, "src", "assets");
const PREVIEW_OUT = process.argv[2] || null;

// Shared chunky retro pixel spec across ALL pets (exact consistency with Little Bear!)
const ART_SIZE = 32;
const EXPORT_SCALE = 2;
const FRAME_SIZE = ART_SIZE * EXPORT_SCALE; // 64x64 px
const ART_BASELINE_Y = 30;
const BASELINE_Y = ART_BASELINE_Y * EXPORT_SCALE; // 60 (rows 60..61 flush on taskbar!)

// Shared cohesive flat cozy palette
const SHARED = {
  OUTLINE: "#3B2314",
  INK: "#23130C",
  BLUSH: "#EA947F",
  SPARKLE: "#FFE57F",
  ZZZ_FILL: "#FFF6E5",
  SHADOW: "#23130C",
};

const CAT_PAL = {
  ...SHARED,
  FUR: "#E68A3E",       // Cozy warm orange tabby
  STRIPE: "#BC6022",    // Tabby stripes & far limbs
  CREAM: "#FFF0D4",     // Cream belly, muzzle & socks
  NOSE: "#E87A72",      // Cute tiny pink cat nose
};

const CATERPILLAR_PAL = {
  ...SHARED,
  BODY: "#72B84A",      // Cozy leaf green
  SHADE: "#4E8E32",     // Segment accent & far feet
  BELLY: "#F4E8A4",     // Soft butter-cream belly & antenna tips
  HIGHLIGHT: "#95D46A", // Tiny fresh leaf highlight dot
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

function drawZzzFrame(frame, ox = 23, oy = 14) {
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
// CHARACTER 2: KUCING OREN (ORANGE TABBY CAT) — Simple Chunky 32x32
// ============================================================================

function drawCatFrontHead(g, hx, hy, opts = {}) {
  const { eye = "open", mouth = "smile", earDy = 0 } = opts;

  // Pointed triangular cat ears!
  // Left ear
  g.rect(hx - 7, hy - 5 + earDy, 4, 3, CAT_PAL.FUR);
  g.rect(hx - 6, hy - 7 + earDy, 2, 2, CAT_PAL.FUR);
  g.px(hx - 6, hy - 6 + earDy, CAT_PAL.FUR);
  g.rect(hx - 6, hy - 5 + earDy, 2, 2, CAT_PAL.CREAM);
  // Right ear
  g.rect(hx + 3, hy - 5 + earDy, 4, 3, CAT_PAL.FUR);
  g.rect(hx + 4, hy - 7 + earDy, 2, 2, CAT_PAL.FUR);
  g.rect(hx + 4, hy - 5 + earDy, 2, 2, CAT_PAL.CREAM);

  // Plump rounded cat head (14x9 art-px)
  g.roundedRect(hx - 7, hy - 4, 14, 9, CAT_PAL.FUR);

  // Cute ginger tabby forehead & cheek stripes!
  g.rect(hx - 2, hy - 4, 1, 2, CAT_PAL.STRIPE);
  g.rect(hx, hy - 4, 1, 3, CAT_PAL.STRIPE);
  g.rect(hx + 2, hy - 4, 1, 2, CAT_PAL.STRIPE);
  g.px(hx - 7, hy, CAT_PAL.STRIPE);
  g.px(hx + 6, hy, CAT_PAL.STRIPE);

  // Cream cat muzzle area
  g.roundedRect(hx - 3, hy + 1, 6, 3, CAT_PAL.CREAM);
  // Cute tiny pink nose
  g.rect(hx - 1, hy + 1, 2, 1, CAT_PAL.NOSE);

  // Cat ":3" / smile mouth
  if (mouth === "smile") {
    g.px(hx - 1, hy + 2, CAT_PAL.OUTLINE);
    g.px(hx + 1, hy + 2, CAT_PAL.OUTLINE);
  } else if (mouth === "open") {
    g.rect(hx - 1, hy + 2, 2, 2, CAT_PAL.OUTLINE);
    g.px(hx, hy + 3, CAT_PAL.NOSE);
  } else if (mouth === "surprised") {
    g.rect(hx - 1, hy + 2, 2, 2, CAT_PAL.INK);
  }

  // Rosy cheeks
  g.px(hx - 6, hy + 1, CAT_PAL.BLUSH);
  g.px(hx + 5, hy + 1, CAT_PAL.BLUSH);

  // Simple expressive eyes (same clean language as Bear!)
  if (eye === "open") {
    g.rect(hx - 4, hy - 1, 1, 2, CAT_PAL.INK);
    g.rect(hx + 3, hy - 1, 1, 2, CAT_PAL.INK);
  } else if (eye === "wide") {
    g.rect(hx - 5, hy - 1, 2, 2, CAT_PAL.INK);
    g.px(hx - 5, hy - 1, CAT_PAL.CREAM);
    g.rect(hx + 3, hy - 1, 2, 2, CAT_PAL.INK);
    g.px(hx + 3, hy - 1, CAT_PAL.CREAM);
  } else if (eye === "blink") {
    g.rect(hx - 5, hy, 2, 1, CAT_PAL.INK);
    g.rect(hx + 3, hy, 2, 1, CAT_PAL.INK);
  } else if (eye === "happy") {
    g.px(hx - 5, hy, CAT_PAL.INK);
    g.px(hx - 4, hy - 1, CAT_PAL.INK);
    g.px(hx - 3, hy, CAT_PAL.INK);
    g.px(hx + 2, hy, CAT_PAL.INK);
    g.px(hx + 3, hy - 1, CAT_PAL.INK);
    g.px(hx + 4, hy, CAT_PAL.INK);
  }
}

function drawCatFront(opts = {}) {
  const {
    cx = 16,
    dy = 0,
    headDy = 0,
    earDy = 0,
    eye = "open",
    mouth = "smile",
    arms = "rest",
    legs = "stand",
    bodyW = 10,
    bodyH = 8,
    tailWag = 0, // -1 | 0 | 1
    shadowW = 6,
    showShadow = true,
    sparkles = [],
  } = opts;

  const g = new ArtGrid();
  const bx = cx - Math.floor(bodyW / 2);
  const by = 20 + dy;

  // Expressive curled striped orange tail peeking out behind body!
  const tx = cx + Math.floor(bodyW / 2);
  const ty = by + 5;
  g.rect(tx - 1, ty, 3, 2, CAT_PAL.FUR);
  g.rect(tx + 2, ty - 2 + tailWag, 2, 3, CAT_PAL.FUR);
  g.rect(tx + 3, ty - 4 + tailWag, 2, 2, CAT_PAL.STRIPE);
  g.px(tx + 2, ty - 1 + tailWag, CAT_PAL.STRIPE);

  // Legs with cute white/cream socks!
  if (legs === "stand") {
    const ly = Math.min(27 + dy, ART_BASELINE_Y - 3);
    g.rect(cx - 4, ly, 3, 3, CAT_PAL.FUR);
    g.rect(cx + 1, ly, 3, 3, CAT_PAL.FUR);
    g.rect(cx - 4, ly + 2, 3, 1, CAT_PAL.CREAM);
    g.rect(cx + 1, ly + 2, 3, 1, CAT_PAL.CREAM);
  } else if (legs === "squat") {
    g.rect(cx - 5, ART_BASELINE_Y - 2, 4, 2, CAT_PAL.FUR);
    g.rect(cx + 1, ART_BASELINE_Y - 2, 4, 2, CAT_PAL.FUR);
    g.rect(cx - 5, ART_BASELINE_Y - 1, 3, 1, CAT_PAL.CREAM);
    g.rect(cx + 2, ART_BASELINE_Y - 1, 3, 1, CAT_PAL.CREAM);
  } else if (legs === "tuck") {
    g.rect(cx - 4, by + bodyH - 1, 3, 2, CAT_PAL.CREAM);
    g.rect(cx + 1, by + bodyH - 1, 3, 2, CAT_PAL.CREAM);
  } else if (legs === "dangleL") {
    g.rect(cx - 4, by + bodyH - 1, 3, 4, CAT_PAL.FUR);
    g.rect(cx - 4, by + bodyH + 2, 3, 1, CAT_PAL.CREAM);
    g.rect(cx + 1, by + bodyH - 1, 3, 3, CAT_PAL.FUR);
    g.rect(cx + 1, by + bodyH + 1, 3, 1, CAT_PAL.CREAM);
  } else if (legs === "dangleR") {
    g.rect(cx - 4, by + bodyH - 1, 3, 3, CAT_PAL.FUR);
    g.rect(cx - 4, by + bodyH + 1, 3, 1, CAT_PAL.CREAM);
    g.rect(cx + 1, by + bodyH - 1, 3, 4, CAT_PAL.FUR);
    g.rect(cx + 1, by + bodyH + 2, 3, 1, CAT_PAL.CREAM);
  } else if (legs === "flailA") {
    g.rect(cx - 5, by + bodyH - 1, 3, 3, CAT_PAL.CREAM);
    g.rect(cx + 2, by + bodyH, 3, 2, CAT_PAL.CREAM);
  } else if (legs === "flailB") {
    g.rect(cx - 4, by + bodyH, 3, 2, CAT_PAL.CREAM);
    g.rect(cx + 2, by + bodyH - 1, 3, 3, CAT_PAL.CREAM);
  }

  // Arms with cream mittens
  if (arms === "rest") {
    g.rect(bx - 2, by + 1, 2, 4, CAT_PAL.FUR);
    g.rect(bx - 2, by + 4, 2, 1, CAT_PAL.CREAM);
    g.rect(bx + bodyW, by + 1, 2, 4, CAT_PAL.FUR);
    g.rect(bx + bodyW, by + 4, 2, 1, CAT_PAL.CREAM);
  } else if (arms === "back") {
    g.rect(bx - 2, by + 2, 2, 3, CAT_PAL.STRIPE);
    g.rect(bx + bodyW, by + 2, 2, 3, CAT_PAL.STRIPE);
  } else if (arms === "up") {
    g.rect(bx - 2, by - 2, 2, 4, CAT_PAL.FUR);
    g.rect(bx - 2, by - 2, 2, 1, CAT_PAL.CREAM);
    g.rect(bx + bodyW, by - 2, 2, 4, CAT_PAL.FUR);
    g.rect(bx + bodyW, by - 2, 2, 1, CAT_PAL.CREAM);
  } else if (arms === "out") {
    g.rect(bx - 3, by + 1, 3, 2, CAT_PAL.FUR);
    g.px(bx - 3, by + 1, CAT_PAL.CREAM);
    g.rect(bx + bodyW, by + 1, 3, 2, CAT_PAL.FUR);
    g.px(bx + bodyW + 2, by + 1, CAT_PAL.CREAM);
  } else if (arms === "waveL") {
    g.rect(bx - 2, by - 2, 2, 4, CAT_PAL.FUR);
    g.rect(bx - 2, by - 2, 2, 1, CAT_PAL.CREAM);
    g.rect(bx + bodyW, by + 1, 2, 3, CAT_PAL.FUR);
  } else if (arms === "waveR") {
    g.rect(bx - 2, by + 1, 2, 3, CAT_PAL.FUR);
    g.rect(bx + bodyW, by - 2, 2, 4, CAT_PAL.FUR);
    g.rect(bx + bodyW, by - 2, 2, 1, CAT_PAL.CREAM);
  }

  // Slimmer cute cat torso + cream chest/belly
  g.roundedRect(bx, by, bodyW, bodyH, CAT_PAL.FUR);
  g.roundedRect(cx - 3, by + 1, 6, Math.max(4, bodyH - 2), CAT_PAL.CREAM);
  g.rect(cx - 3, by, 6, 1, CAT_PAL.STRIPE);

  // Head
  drawCatFrontHead(g, cx, 15 + dy + headDy, { eye, mouth, earDy });

  g.outline(CAT_PAL.OUTLINE);
  drawSparkles(g, sparkles);
  if (showShadow) g.shadow(cx, ART_BASELINE_Y, shadowW);
  return g;
}

function drawCatWalkFrame(frame) {
  const steps = [
    { bob: 0, nearLegX: 3, nearLegY: 0, farLegX: -3, farLegY: 0, nearArmX: -2, farArmX: 2, tailDy: 0 },
    { bob: 1, nearLegX: 1, nearLegY: 0, farLegX: -1, farLegY: -1, nearArmX: -1, farArmX: 1, tailDy: 1 },
    { bob: 0, nearLegX: -1, nearLegY: -1, farLegX: 1, farLegY: 0, nearArmX: 1, farArmX: -1, tailDy: 0 },
    { bob: 0, nearLegX: -3, nearLegY: 0, farLegX: 3, farLegY: 0, nearArmX: 2, farArmX: -2, tailDy: -1 },
    { bob: 1, nearLegX: -1, nearLegY: -1, farLegX: 1, farLegY: 0, nearArmX: 1, farArmX: -1, tailDy: 0 },
    { bob: 0, nearLegX: 1, nearLegY: 0, farLegX: -1, farLegY: -1, nearArmX: -1, farArmX: 1, tailDy: 1 },
  ];
  const s = steps[frame];
  const g = new ArtGrid();
  const cx = 15;
  const by = 19 + s.bob;
  const hx = 17;
  const hy = 14 + s.bob;

  // Upright cheerful striped cat tail at the back!
  g.rect(cx - 8, by + 2, 3, 2, CAT_PAL.FUR);
  g.rect(cx - 9, by - 2 + s.tailDy, 2, 5, CAT_PAL.FUR);
  g.rect(cx - 8, by - 4 + s.tailDy, 2, 2, CAT_PAL.STRIPE);
  g.px(cx - 9, by + s.tailDy, CAT_PAL.STRIPE);

  // Far ear
  g.rect(hx + 2, hy - 6, 3, 3, CAT_PAL.STRIPE);
  g.px(hx + 3, hy - 7, CAT_PAL.STRIPE);

  // Far arm & leg
  g.rect(cx + 3 + s.farArmX, by + 1, 2, 4, CAT_PAL.STRIPE);
  g.rect(cx + s.farLegX, Math.min(26 + s.farLegY, ART_BASELINE_Y - 3), 3, 4, CAT_PAL.STRIPE);

  // Torso + cream belly + back tabby stripes
  g.roundedRect(cx - 5, by, 11, 8, CAT_PAL.FUR);
  g.rect(cx - 3, by, 2, 2, CAT_PAL.STRIPE);
  g.rect(cx, by, 2, 2, CAT_PAL.STRIPE);
  g.rect(cx + 2, by + 1, 4, 5, CAT_PAL.CREAM);

  // Near leg (with cute cream sock)
  const nly = Math.min(26 + s.nearLegY, ART_BASELINE_Y - 3);
  g.rect(cx - 1 + s.nearLegX, nly, 3, 4, CAT_PAL.FUR);
  g.rect(cx - 1 + s.nearLegX, nly + 3, 3, 1, CAT_PAL.CREAM);

  // Near arm
  g.rect(cx - 1 + s.nearArmX, by + 1, 3, 4, CAT_PAL.STRIPE);
  g.rect(cx - 1 + s.nearArmX, by + 1, 2, 4, CAT_PAL.FUR);

  // Side cat head
  g.roundedRect(hx - 6, hy - 4, 12, 9, CAT_PAL.FUR);
  g.rect(hx - 1, hy - 4, 1, 2, CAT_PAL.STRIPE);
  g.rect(hx + 1, hy - 4, 1, 2, CAT_PAL.STRIPE);
  // Near pointed ear
  g.rect(hx - 5, hy - 6, 4, 3, CAT_PAL.FUR);
  g.rect(hx - 4, hy - 7, 2, 2, CAT_PAL.FUR);
  g.rect(hx - 4, hy - 5, 2, 2, CAT_PAL.CREAM);

  // Cute cat muzzle + pink nose + eye + blush
  g.rect(hx + 3, hy + 1, 4, 3, CAT_PAL.CREAM);
  g.px(hx + 6, hy + 1, CAT_PAL.NOSE);
  g.px(hx + 5, hy + 3, CAT_PAL.OUTLINE);
  g.rect(hx + 2, hy - 1, 1, 2, CAT_PAL.INK);
  g.px(hx, hy + 2, CAT_PAL.BLUSH);

  g.outline(CAT_PAL.OUTLINE);
  g.shadow(cx + 1, ART_BASELINE_Y, 6);
  return g;
}

function drawCatSitFrame(frame) {
  if (frame === 0) return drawCatFront({ dy: 0 });
  if (frame === 1) return drawCatFront({ dy: 2, legs: "squat", bodyW: 12, bodyH: 7 });

  const states = [
    { headDy: 0, tailX: 0, eye: "open" },
    { headDy: -1, tailX: 1, eye: "open" },
    { headDy: 0, tailX: 1, eye: "blink" },
    { headDy: 0, tailX: 0, eye: "open" },
  ];
  const s = states[frame - 2];
  const g = new ArtGrid();
  const cx = 16;

  // Classic cozy seated cat silhouette resting flush on baseline
  g.roundedRect(cx - 6, 21, 12, 9, CAT_PAL.FUR);
  g.roundedRect(cx - 3, 22, 6, 6, CAT_PAL.CREAM);
  // Cute front paws tucked neatly together
  g.rect(cx - 4, 28, 3, 2, CAT_PAL.CREAM);
  g.rect(cx + 1, 28, 3, 2, CAT_PAL.CREAM);
  // Tail curled snugly around right side (swishing slightly!)
  g.rect(cx + 6, 26, 3 + s.tailX, 3, CAT_PAL.FUR);
  g.rect(cx + 8 + s.tailX, 24, 2, 3, CAT_PAL.STRIPE);
  g.px(cx + 6, 27, CAT_PAL.STRIPE);

  drawCatFrontHead(g, cx, 16 + s.headDy, { eye: s.eye, mouth: "smile" });
  g.outline(CAT_PAL.OUTLINE);
  g.shadow(cx, ART_BASELINE_Y, 8);
  return g;
}

function drawCatSleepFrame(frame) {
  const breath = [0, 0, 1, 1, 0, 0][frame];
  const g = new ArtGrid();

  // Curled-up orange croissant cat loaf!
  g.roundedRect(6, 22 - breath, 14, 8 + breath, CAT_PAL.FUR);
  g.rect(10, 22 - breath, 2, 3, CAT_PAL.STRIPE);
  g.rect(14, 22 - breath, 2, 3, CAT_PAL.STRIPE);
  // Tail wrapped around back & front
  g.rect(5, 26, 3, 4, CAT_PAL.STRIPE);
  g.rect(10, 28, 5, 2, CAT_PAL.CREAM);

  // Cozy cat head tucked right
  const hx = 21;
  const hy = 24;
  g.roundedRect(hx - 5, hy - 4, 10, 8, CAT_PAL.FUR);
  // Pointed ears
  g.rect(hx - 4, hy - 6, 3, 3, CAT_PAL.FUR);
  g.px(hx - 3, hy - 7, CAT_PAL.FUR);
  g.px(hx - 3, hy - 5, CAT_PAL.CREAM);
  g.rect(hx + 2, hy - 6, 3, 3, CAT_PAL.STRIPE);

  // Snout + peaceful closed eye + blush + tucked cream paw
  g.rect(hx + 3, hy, 4, 3, CAT_PAL.CREAM);
  g.px(hx + 6, hy, CAT_PAL.NOSE);
  g.rect(hx, hy, 2, 1, CAT_PAL.INK);
  g.px(hx - 1, hy + 2, CAT_PAL.BLUSH);
  g.rect(hx + 1, 28, 4, 2, CAT_PAL.CREAM);

  g.outline(CAT_PAL.OUTLINE);
  g.shadow(16, ART_BASELINE_Y, 11);
  return g;
}

// ============================================================================
// CHARACTER 3: ULAT (COZY LEAF-GREEN CATERPILLAR) — Simple Chunky 32x32
// ============================================================================

function drawCaterpillarHead(g, hx, hy, opts = {}) {
  const { eye = "open", mouth = "smile", antDx = 0, antDy = 0, side = false } = opts;

  // Two adorable antennae with cream-yellow tips!
  if (side) {
    // Side-view antennae tilted slightly forward
    g.rect(hx + 1, hy - 6 + antDy, 1, 3, CATERPILLAR_PAL.SHADE);
    g.rect(hx + 1 + antDx, hy - 8 + antDy, 2, 2, CATERPILLAR_PAL.BELLY);
    g.rect(hx - 2, hy - 6 + antDy, 1, 3, CATERPILLAR_PAL.SHADE);
    g.rect(hx - 3 + antDx, hy - 8 + antDy, 2, 2, CATERPILLAR_PAL.BELLY);
  } else {
    g.rect(hx - 3, hy - 6 + antDy, 1, 3, CATERPILLAR_PAL.SHADE);
    g.rect(hx - 4 + antDx, hy - 8 + antDy, 2, 2, CATERPILLAR_PAL.BELLY);
    g.rect(hx + 2, hy - 6 + antDy, 1, 3, CATERPILLAR_PAL.SHADE);
    g.rect(hx + 2 - antDx, hy - 8 + antDy, 2, 2, CATERPILLAR_PAL.BELLY);
  }

  // Plump round caterpillar head (10x9 art-px)
  g.roundedRect(hx - 5, hy - 4, 10, 9, CATERPILLAR_PAL.BODY);
  g.px(hx - 3, hy - 3, CATERPILLAR_PAL.HIGHLIGHT);
  g.px(hx - 2, hy - 3, CATERPILLAR_PAL.HIGHLIGHT);

  if (side) {
    // Facing right face
    if (eye === "open") {
      g.rect(hx + 2, hy - 1, 1, 2, CATERPILLAR_PAL.INK);
    } else if (eye === "blink" || eye === "sleep") {
      g.rect(hx + 1, hy, 2, 1, CATERPILLAR_PAL.INK);
    } else if (eye === "happy") {
      g.px(hx + 1, hy, CATERPILLAR_PAL.INK);
      g.px(hx + 2, hy - 1, CATERPILLAR_PAL.INK);
      g.px(hx + 3, hy, CATERPILLAR_PAL.INK);
    } else if (eye === "wide") {
      g.rect(hx + 1, hy - 1, 2, 2, CATERPILLAR_PAL.INK);
      g.px(hx + 1, hy - 1, CATERPILLAR_PAL.BELLY);
    }
    g.px(hx, hy + 2, CATERPILLAR_PAL.BLUSH);
    if (mouth === "smile") {
      g.rect(hx + 2, hy + 2, 2, 1, CATERPILLAR_PAL.OUTLINE);
    } else if (mouth === "open") {
      g.rect(hx + 2, hy + 2, 2, 2, CATERPILLAR_PAL.OUTLINE);
    }
  } else {
    // Front face (cute symmetric!)
    if (eye === "open") {
      g.rect(hx - 3, hy - 1, 1, 2, CATERPILLAR_PAL.INK);
      g.rect(hx + 2, hy - 1, 1, 2, CATERPILLAR_PAL.INK);
    } else if (eye === "wide") {
      g.rect(hx - 4, hy - 1, 2, 2, CATERPILLAR_PAL.INK);
      g.px(hx - 4, hy - 1, CATERPILLAR_PAL.BELLY);
      g.rect(hx + 2, hy - 1, 2, 2, CATERPILLAR_PAL.INK);
      g.px(hx + 2, hy - 1, CATERPILLAR_PAL.BELLY);
    } else if (eye === "blink") {
      g.rect(hx - 4, hy, 2, 1, CATERPILLAR_PAL.INK);
      g.rect(hx + 2, hy, 2, 1, CATERPILLAR_PAL.INK);
    } else if (eye === "happy") {
      g.px(hx - 4, hy, CATERPILLAR_PAL.INK);
      g.px(hx - 3, hy - 1, CATERPILLAR_PAL.INK);
      g.px(hx - 2, hy, CATERPILLAR_PAL.INK);
      g.px(hx + 1, hy, CATERPILLAR_PAL.INK);
      g.px(hx + 2, hy - 1, CATERPILLAR_PAL.INK);
      g.px(hx + 3, hy, CATERPILLAR_PAL.INK);
    }
    g.px(hx - 4, hy + 2, CATERPILLAR_PAL.BLUSH);
    g.px(hx + 3, hy + 2, CATERPILLAR_PAL.BLUSH);
    if (mouth === "smile") {
      g.rect(hx - 1, hy + 2, 2, 1, CATERPILLAR_PAL.OUTLINE);
    } else if (mouth === "open") {
      g.rect(hx - 1, hy + 2, 2, 2, CATERPILLAR_PAL.OUTLINE);
      g.px(hx, hy + 3, CATERPILLAR_PAL.BLUSH);
    } else if (mouth === "surprised") {
      g.rect(hx - 1, hy + 2, 2, 2, CATERPILLAR_PAL.INK);
    }
  }
}

function drawCaterpillarSegment(g, sx, sy, w = 7, h = 7, isBack = false) {
  g.roundedRect(sx - Math.floor(w / 2), sy - Math.floor(h / 2), w, h, CATERPILLAR_PAL.BODY);
  // Cozy cream belly stripe along bottom of segment
  g.rect(sx - Math.floor(w / 2) + 1, sy + Math.floor(h / 2) - 2, w - 2, 2, CATERPILLAR_PAL.BELLY);
  // Little darker moss-green stripe separating segments
  g.rect(sx - 1, sy - Math.floor(h / 2), 2, 2, isBack ? CATERPILLAR_PAL.SHADE : CATERPILLAR_PAL.HIGHLIGHT);
}

/**
 * Side-resting / inching cozy caterpillar (Master, Idle, Walk, Sleep).
 */
function drawCaterpillarBody(opts = {}) {
  const {
    // 4 segments from tail (left) to head (right)
    segs = [
      { x: 8, y: 25, w: 6, h: 6 },
      { x: 13, y: 25, w: 7, h: 7 },
      { x: 18, y: 25, w: 7, h: 7 },
    ],
    hx = 23,
    hy = 23,
    eye = "open",
    mouth = "smile",
    antDx = 0,
    antDy = 0,
    showFeet = true,
    showShadow = true,
    shadowW = 10,
    sparkles = [],
  } = opts;

  const g = new ArtGrid();

  // Tiny stubby caterpillar feet resting flush on ART_BASELINE_Y - 1 = 29
  if (showFeet) {
    for (const seg of segs) {
      if (seg.y >= 24) {
        g.rect(seg.x - 1, ART_BASELINE_Y - 2, 2, 2, CATERPILLAR_PAL.SHADE);
      }
    }
    if (hy >= 21) {
      g.rect(hx - 1, ART_BASELINE_Y - 2, 2, 2, CATERPILLAR_PAL.SHADE);
    }
  }

  // Draw segments back-to-front so front segments overlap cleanly!
  segs.forEach((seg, idx) => {
    drawCaterpillarSegment(g, seg.x, seg.y, seg.w, seg.h, idx % 2 === 0);
  });

  drawCaterpillarHead(g, hx, hy, { eye, mouth, antDx, antDy, side: true });

  g.outline(CATERPILLAR_PAL.OUTLINE);
  drawSparkles(g, sparkles);
  if (showShadow) g.shadow(16, ART_BASELINE_Y, shadowW);
  return g;
}

/**
 * Perked-up / curious front-facing caterpillar (Sit, Jump, Happy, Drag, Fall).
 */
function drawCaterpillarPerked(opts = {}) {
  const {
    cx = 16,
    dy = 0,
    eye = "open",
    mouth = "smile",
    antDx = 0,
    antDy = 0,
    wiggleX = 0,
    showShadow = true,
    shadowW = 7,
    sparkles = [],
    grounded = true,
  } = opts;

  const g = new ArtGrid();

  // Lower coiled segments behind/below
  const baseY = grounded ? ART_BASELINE_Y - 4 : 26 + dy;
  drawCaterpillarSegment(g, cx - 5 - wiggleX, baseY, 7, 6, true);
  drawCaterpillarSegment(g, cx + 5 + wiggleX, baseY, 7, 6, true);
  drawCaterpillarSegment(g, cx, baseY - 2, 9, 8, false);

  // Cute tiny front feet
  if (grounded) {
    g.rect(cx - 5, ART_BASELINE_Y - 2, 2, 2, CATERPILLAR_PAL.SHADE);
    g.rect(cx + 3, ART_BASELINE_Y - 2, 2, 2, CATERPILLAR_PAL.SHADE);
  }

  drawCaterpillarHead(g, cx + wiggleX, 17 + dy, { eye, mouth, antDx, antDy, side: false });

  g.outline(CATERPILLAR_PAL.OUTLINE);
  drawSparkles(g, sparkles);
  if (showShadow) g.shadow(cx, ART_BASELINE_Y, shadowW);
  return g;
}

function drawCaterpillarWalkFrame(frame) {
  // Adorable 6-frame real inchworm wave! (Extend -> Arch up -> Pull tail -> Settle!)
  const poses = [
    // 0: Stretched cozy neutral
    { segs: [{ x: 7, y: 25, w: 6, h: 6 }, { x: 13, y: 25, w: 7, h: 7 }, { x: 18, y: 25, w: 7, h: 7 }], hx: 23, hy: 23, antDx: 0, antDy: 0 },
    // 1: Tail pulls in, middle begins arching
    { segs: [{ x: 9, y: 25, w: 6, h: 6 }, { x: 14, y: 23, w: 7, h: 7 }, { x: 19, y: 24, w: 7, h: 7 }], hx: 23, hy: 23, antDx: 0, antDy: -1 },
    // 2: Full squishy inchworm arch!
    { segs: [{ x: 11, y: 25, w: 6, h: 6 }, { x: 15, y: 21, w: 7, h: 7 }, { x: 19, y: 23, w: 7, h: 7 }], hx: 22, hy: 23, antDx: -1, antDy: -1 },
    // 3: Head reaches forward!
    { segs: [{ x: 10, y: 25, w: 6, h: 6 }, { x: 15, y: 22, w: 7, h: 7 }, { x: 20, y: 24, w: 7, h: 7 }], hx: 24, hy: 22, antDx: 1, antDy: 0 },
    // 4: Extending forward smoothly
    { segs: [{ x: 9, y: 25, w: 6, h: 6 }, { x: 14, y: 24, w: 7, h: 7 }, { x: 19, y: 25, w: 7, h: 7 }], hx: 24, hy: 23, antDx: 1, antDy: 0 },
    // 5: Settle into stride
    { segs: [{ x: 8, y: 25, w: 6, h: 6 }, { x: 13, y: 25, w: 7, h: 7 }, { x: 18, y: 25, w: 7, h: 7 }], hx: 23, hy: 23, antDx: 0, antDy: 0 },
  ];
  return drawCaterpillarBody(poses[frame]);
}

function drawCaterpillarDragFrame(frame) {
  // Cute squirming vertical dangling caterpillar!
  const wiggles = [
    [-1, 1, -1],
    [0, 0, 1],
    [1, -1, 0],
    [0, 1, -1],
  ][frame];
  const g = new ArtGrid();
  drawCaterpillarSegment(g, 16 + wiggles[2], 26, 6, 6, true);
  drawCaterpillarSegment(g, 16 + wiggles[1], 22, 7, 6, false);
  drawCaterpillarSegment(g, 16 + wiggles[0], 18, 7, 6, true);
  drawCaterpillarHead(g, 16, 13, { eye: "wide", mouth: "surprised", antDx: wiggles[0], side: false });
  g.outline(CATERPILLAR_PAL.OUTLINE);
  return g;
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
  return { label, frameCount: frames64.length, bounds: { x: minX, y: minY, width: maxX - minX + 1, height: maxY - minY + 1 } };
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

// --- Build Orange Cat ---
const catAnims = {
  master: drawCatFront({ dy: 0 }),
  zzz: Array.from({ length: 3 }, (_, i) => drawZzzFrame(i, 23, 14)),
  sheets: [
    {
      dir: "idle",
      file: "idle-sheet.png",
      art: [
        drawCatFront({ dy: 0, tailWag: 0 }),
        drawCatFront({ dy: 0, headDy: -1, tailWag: 1 }),
        drawCatFront({ dy: 0, headDy: -1, earDy: -1, tailWag: 0 }),
        drawCatFront({ dy: 0, tailWag: -1 }),
        drawCatFront({ dy: 0, eye: "blink", tailWag: 0 }),
        drawCatFront({ dy: 0, tailWag: 0 }),
      ],
    },
    { dir: "walk", file: "walk-sheet.png", art: Array.from({ length: 6 }, (_, i) => drawCatWalkFrame(i)) },
    { dir: "sit", file: "sit-sheet.png", art: Array.from({ length: 6 }, (_, i) => drawCatSitFrame(i)) },
    { dir: "sleep", file: "sleep-sheet.png", art: Array.from({ length: 6 }, (_, i) => drawCatSleepFrame(i)) },
    {
      dir: "jump",
      file: "jump-sheet.png",
      allowAirborne: true,
      art: [
        drawCatFront({ dy: 2, bodyW: 12, bodyH: 7, arms: "back", legs: "squat", shadowW: 7 }),
        drawCatFront({ dy: -3, arms: "up", legs: "stand", eye: "wide", mouth: "open", shadowW: 5 }),
        drawCatFront({ dy: -6, arms: "up", legs: "tuck", eye: "happy", mouth: "open", shadowW: 3 }),
        drawCatFront({ dy: -3, arms: "out", legs: "tuck", shadowW: 5 }),
        drawCatFront({ dy: 2, bodyW: 12, bodyH: 7, arms: "out", legs: "squat", eye: "blink", shadowW: 7 }),
        drawCatFront({ dy: 0, arms: "rest", legs: "stand", shadowW: 6 }),
      ],
    },
    {
      dir: "happy",
      file: "happy-sheet.png",
      allowAirborne: true,
      art: [
        drawCatFront({ dy: 1, arms: "waveL", legs: "squat", eye: "happy", mouth: "open", tailWag: 1, sparkles: [{ x: 6, y: 7, cross: false }] }),
        drawCatFront({ dy: -2, arms: "up", legs: "tuck", eye: "happy", mouth: "open", tailWag: -1, shadowW: 4, sparkles: [{ x: 6, y: 6, cross: true }, { x: 26, y: 8, cross: false }] }),
        drawCatFront({ dy: -1, arms: "waveR", legs: "tuck", eye: "happy", mouth: "open", tailWag: 1, shadowW: 5, sparkles: [{ x: 26, y: 6, cross: true }] }),
        drawCatFront({ dy: 1, arms: "out", legs: "squat", eye: "happy", mouth: "smile", tailWag: 0, sparkles: [{ x: 7, y: 8, cross: false }] }),
        drawCatFront({ dy: -2, arms: "waveL", legs: "tuck", eye: "happy", mouth: "open", tailWag: -1, shadowW: 4, sparkles: [{ x: 6, y: 6, cross: true }, { x: 25, y: 7, cross: false }] }),
        drawCatFront({ dy: 0, arms: "waveR", legs: "stand", eye: "happy", mouth: "smile", tailWag: 1, sparkles: [{ x: 26, y: 7, cross: false }] }),
      ],
    },
    {
      dir: "drag",
      file: "drag-sheet.png",
      allowAirborne: true,
      art: [
        drawCatFront({ dy: -2, arms: "out", legs: "dangleL", eye: "wide", mouth: "surprised", tailWag: -1, showShadow: false }),
        drawCatFront({ dy: -2, earDy: -1, arms: "up", legs: "dangleR", eye: "wide", mouth: "surprised", tailWag: 1, showShadow: false }),
        drawCatFront({ dy: -2, arms: "out", legs: "dangleL", eye: "open", mouth: "surprised", tailWag: 0, showShadow: false }),
        drawCatFront({ dy: -2, earDy: -1, arms: "up", legs: "dangleR", eye: "wide", mouth: "surprised", tailWag: -1, showShadow: false }),
      ],
    },
    {
      dir: "fall",
      file: "fall-sheet.png",
      allowAirborne: true,
      art: [
        drawCatFront({ dy: -2, arms: "up", legs: "flailA", eye: "wide", mouth: "surprised", tailWag: 1, showShadow: false }),
        drawCatFront({ dy: -2, arms: "out", legs: "flailB", eye: "wide", mouth: "surprised", tailWag: -1, showShadow: false }),
      ],
    },
  ],
};

// --- Build Cozy Leaf-Green Caterpillar ---
const caterpillarAnims = {
  master: drawCaterpillarBody({ antDy: 0 }),
  zzz: Array.from({ length: 3 }, (_, i) => drawZzzFrame(i, 23, 12)),
  sheets: [
    {
      dir: "idle",
      file: "idle-sheet.png",
      art: [
        drawCaterpillarBody({ hy: 23, antDy: 0, eye: "open" }),
        drawCaterpillarBody({ hy: 22, antDy: -1, eye: "open" }),
        drawCaterpillarBody({ hy: 22, antDx: 1, antDy: -1, eye: "open" }),
        drawCaterpillarBody({ hy: 23, antDy: 0, eye: "open" }),
        drawCaterpillarBody({ hy: 23, antDy: 0, eye: "blink" }),
        drawCaterpillarBody({ hy: 23, antDy: 0, eye: "open" }),
      ],
    },
    { dir: "walk", file: "walk-sheet.png", art: Array.from({ length: 6 }, (_, i) => drawCaterpillarWalkFrame(i)) },
    {
      dir: "sit",
      file: "sit-sheet.png",
      art: [
        drawCaterpillarBody({ hy: 23 }),
        drawCaterpillarBody({ hy: 20, segs: [{ x: 9, y: 25, w: 6, h: 6 }, { x: 14, y: 25, w: 7, h: 7 }, { x: 18, y: 23, w: 7, h: 7 }], hx: 20 }),
        drawCaterpillarPerked({ dy: 0, antDx: 0, eye: "open" }),
        drawCaterpillarPerked({ dy: -1, antDx: 1, antDy: -1, eye: "open" }),
        drawCaterpillarPerked({ dy: 0, antDx: 0, eye: "blink" }),
        drawCaterpillarPerked({ dy: 0, antDx: -1, eye: "open" }),
      ],
    },
    {
      dir: "sleep",
      file: "sleep-sheet.png",
      art: [
        drawCaterpillarBody({ hy: 24, antDy: 1, eye: "sleep", mouth: "smile" }),
        drawCaterpillarBody({ hy: 24, antDy: 1, eye: "sleep", mouth: "smile", segs: [{ x: 8, y: 25, w: 6, h: 6 }, { x: 13, y: 24, w: 7, h: 8 }, { x: 18, y: 24, w: 7, h: 8 }] }),
        drawCaterpillarBody({ hy: 24, antDy: 1, eye: "sleep", mouth: "smile", segs: [{ x: 8, y: 25, w: 6, h: 6 }, { x: 13, y: 24, w: 7, h: 8 }, { x: 18, y: 24, w: 7, h: 8 }] }),
        drawCaterpillarBody({ hy: 24, antDy: 1, eye: "sleep", mouth: "smile" }),
        drawCaterpillarBody({ hy: 24, antDy: 1, eye: "sleep", mouth: "smile" }),
        drawCaterpillarBody({ hy: 24, antDy: 1, eye: "sleep", mouth: "smile" }),
      ],
    },
    {
      dir: "jump",
      file: "jump-sheet.png",
      allowAirborne: true,
      art: [
        drawCaterpillarPerked({ dy: 2, eye: "open", shadowW: 8 }),
        drawCaterpillarPerked({ dy: -3, eye: "wide", mouth: "open", grounded: false, shadowW: 5 }),
        drawCaterpillarPerked({ dy: -6, eye: "happy", mouth: "open", grounded: false, antDy: -1, shadowW: 3 }),
        drawCaterpillarPerked({ dy: -3, eye: "open", grounded: false, shadowW: 5 }),
        drawCaterpillarPerked({ dy: 2, eye: "blink", shadowW: 8 }),
        drawCaterpillarPerked({ dy: 0, eye: "open", shadowW: 7 }),
      ],
    },
    {
      dir: "happy",
      file: "happy-sheet.png",
      allowAirborne: true,
      art: [
        drawCaterpillarPerked({ dy: 1, eye: "happy", mouth: "open", wiggleX: -1, sparkles: [{ x: 6, y: 8, cross: false }] }),
        drawCaterpillarPerked({ dy: -2, eye: "happy", mouth: "open", grounded: false, antDy: -1, shadowW: 5, sparkles: [{ x: 6, y: 7, cross: true }, { x: 26, y: 9, cross: false }] }),
        drawCaterpillarPerked({ dy: -1, eye: "happy", mouth: "open", wiggleX: 1, grounded: false, shadowW: 5, sparkles: [{ x: 26, y: 7, cross: true }] }),
        drawCaterpillarPerked({ dy: 1, eye: "happy", mouth: "smile", sparkles: [{ x: 7, y: 9, cross: false }] }),
        drawCaterpillarPerked({ dy: -2, eye: "happy", mouth: "open", wiggleX: -1, grounded: false, antDy: -1, shadowW: 5, sparkles: [{ x: 6, y: 7, cross: true }] }),
        drawCaterpillarPerked({ dy: 0, eye: "happy", mouth: "smile", sparkles: [{ x: 26, y: 8, cross: false }] }),
      ],
    },
    { dir: "drag", file: "drag-sheet.png", allowAirborne: true, art: Array.from({ length: 4 }, (_, i) => drawCaterpillarDragFrame(i)) },
    {
      dir: "fall",
      file: "fall-sheet.png",
      allowAirborne: true,
      art: [
        drawCaterpillarPerked({ dy: -2, eye: "wide", mouth: "surprised", antDy: -1, grounded: false, showShadow: false }),
        drawCaterpillarPerked({ dy: -2, eye: "wide", mouth: "surprised", wiggleX: 1, antDy: -1, grounded: false, showShadow: false }),
      ],
    },
  ],
};

const catReport = buildCharacter("cats", "orange-cat-master.png", CAT_PAL, catAnims);
const catpReport = buildCharacter("caterpillars", "caterpillar-master.png", CATERPILLAR_PAL, caterpillarAnims);

console.log("=== Orange Cat & Caterpillar Validation PASSED ===");
for (const r of [...catReport, ...catpReport]) {
  console.log(`${r.label.padEnd(20)} | frames=${r.frameCount} | bounds=(${r.bounds.x},${r.bounds.y},${r.bounds.width}x${r.bounds.height})`);
}

if (PREVIEW_OUT) {
  const ZOOM = 3;
  const CELL = FRAME_SIZE * ZOOM;
  const PAD = 6;
  const rows = [
    [catAnims.master, catAnims.sheets[1].art[0], catAnims.sheets[1].art[3], catAnims.sheets[2].art[2], (() => { const c = new ArtGrid(); c.blit(catAnims.sheets[3].art[2]); c.blit(catAnims.zzz[1]); return c; })(), catAnims.sheets[4].art[2], catAnims.sheets[5].art[1], catAnims.sheets[6].art[0]],
    [caterpillarAnims.master, caterpillarAnims.sheets[1].art[0], caterpillarAnims.sheets[1].art[2], caterpillarAnims.sheets[2].art[2], (() => { const c = new ArtGrid(); c.blit(caterpillarAnims.sheets[3].art[2]); c.blit(caterpillarAnims.zzz[1]); return c; })(), caterpillarAnims.sheets[4].art[2], caterpillarAnims.sheets[5].art[1], caterpillarAnims.sheets[6].art[0]],
  ];
  const outW = 8 * (CELL + PAD) + PAD;
  const outH = 2 * (CELL + PAD) + PAD;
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
  console.log("Saved new pets preview:", PREVIEW_OUT);
}
