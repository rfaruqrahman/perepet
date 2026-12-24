import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const PROJECT_ROOT = path.resolve(__dirname, "..");
const ASSETS_ROOT = path.join(PROJECT_ROOT, "src", "assets", "bears");
const PREVIEW_OUT = process.argv[2] || null;

// Author on a clean, chunky 32x32 retro pixel grid, upscaled exact 2x -> 64x64 PNG!
const ART_SIZE = 32;
const EXPORT_SCALE = 2;
const FRAME_SIZE = ART_SIZE * EXPORT_SCALE; // 64x64 px
const ART_BASELINE_Y = 30;
const BASELINE_Y = ART_BASELINE_Y * EXPORT_SCALE; // 60

// Simple Cozy Pixel Palette (only 10 clean flat colors — zero noisy gradients!)
const PAL = {
  OUTLINE: "#3B2314",   // Crisp cozy dark-brown outline
  FUR: "#9C5E37",       // Clean flat warm medium brown fur
  FUR_SHADE: "#784425", // Simple darker shade for back limbs & subtle depth
  CREAM: "#F7E9CF",     // Clean cream belly & inner ears
  MUZZLE: "#EDD5B2",    // Simple beige muzzle & cute paw pads
  INK: "#23130C",       // Crisp dark eyes & button nose
  BLUSH: "#EA947F",     // Cute soft pink cheeks
  SPARKLE: "#FFE57F",   // Simple golden sparkle
  ZZZ_FILL: "#FFF6E5",  // Crisp Zzz fill
  SHADOW: "#23130C",    // Subtle pixel shadow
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

  // Clean rounded box (cuts the 4 corner pixels for adorable chunky chibi shapes!)
  roundedRect(x, y, w, h, hex) {
    const x0 = Math.round(x);
    const y0 = Math.round(y);
    const rw = Math.round(w);
    const rh = Math.round(h);
    this.rect(x0 + 1, y0, rw - 2, rh, hex);
    this.rect(x0, y0 + 1, rw, rh - 2, hex);
  }

  // Crisp 1 art-pixel dark outline around all opaque pixels
  outline(hex = PAL.OUTLINE) {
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

  // Simple flat 1px pixel shadow strictly beneath transparent pixels
  shadow(cx, y, halfW) {
    const x0 = Math.round(cx - halfW);
    const x1 = Math.round(cx + halfW);
    for (let x = x0; x <= x1; x++) {
      if (this.inBounds(x, y) && this.alphaAt(x, y) === 0) {
        const edge = x === x0 || x === x1;
        this.px(x, y, PAL.SHADOW, edge ? 36 : 68);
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

  /** Nearest-neighbor integer upscaling to 64x64 RGBA buffer */
  upscale(scale = EXPORT_SCALE) {
    const outW = this.width * scale;
    const outH = this.height * scale;
    const out = new Uint8Array(outW * outH * 4);
    for (let y = 0; y < this.height; y++) {
      for (let x = 0; x < this.width; x++) {
        const si = (y * this.width + x) * 4;
        const r = this.data[si];
        const g = this.data[si + 1];
        const b = this.data[si + 2];
        const a = this.data[si + 3];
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

// --- Simple Chunky Little Bear Drawing Primitives (32x32 grid) ---

function drawFrontHead(g, hx, hy, opts = {}) {
  const { eye = "open", mouth = "smile", earDy = 0 } = opts;

  // Small rounded ears
  g.roundedRect(hx - 7, hy - 6 + earDy, 4, 4, PAL.FUR);
  g.rect(hx - 6, hy - 5 + earDy, 2, 2, PAL.CREAM);
  g.roundedRect(hx + 3, hy - 6 + earDy, 4, 4, PAL.FUR);
  g.rect(hx + 4, hy - 5 + earDy, 2, 2, PAL.CREAM);

  // Large cute rounded head (14x10 art-px)
  g.roundedRect(hx - 7, hy - 4, 14, 10, PAL.FUR);

  // Beige muzzle (6x3 art-px)
  g.roundedRect(hx - 3, hy + 1, 6, 4, PAL.MUZZLE);
  // Button nose
  g.rect(hx - 1, hy + 1, 2, 1, PAL.INK);
  // Simple cozy mouth
  if (mouth === "smile") {
    g.px(hx - 1, hy + 3, PAL.OUTLINE);
    g.px(hx, hy + 2, PAL.OUTLINE);
    g.px(hx + 1, hy + 3, PAL.OUTLINE);
  } else if (mouth === "open") {
    g.rect(hx - 1, hy + 2, 2, 2, PAL.OUTLINE);
    g.px(hx, hy + 3, PAL.BLUSH);
  } else if (mouth === "surprised") {
    g.rect(hx - 1, hy + 2, 2, 2, PAL.INK);
  }

  // Cute rosy cheeks
  g.px(hx - 6, hy + 2, PAL.BLUSH);
  g.px(hx + 5, hy + 2, PAL.BLUSH);

  // Simple expressive eyes
  if (eye === "open") {
    g.rect(hx - 4, hy - 1, 1, 2, PAL.INK);
    g.rect(hx + 3, hy - 1, 1, 2, PAL.INK);
  } else if (eye === "wide") {
    g.rect(hx - 5, hy - 1, 2, 2, PAL.INK);
    g.px(hx - 5, hy - 1, PAL.CREAM);
    g.rect(hx + 3, hy - 1, 2, 2, PAL.INK);
    g.px(hx + 3, hy - 1, PAL.CREAM);
  } else if (eye === "blink") {
    g.rect(hx - 5, hy, 2, 1, PAL.INK);
    g.rect(hx + 3, hy, 2, 1, PAL.INK);
  } else if (eye === "happy") {
    g.px(hx - 5, hy, PAL.INK);
    g.px(hx - 4, hy - 1, PAL.INK);
    g.px(hx - 3, hy, PAL.INK);
    g.px(hx + 2, hy, PAL.INK);
    g.px(hx + 3, hy - 1, PAL.INK);
    g.px(hx + 4, hy, PAL.INK);
  }
}

function drawFrontBear(opts = {}) {
  const {
    cx = 16,
    dy = 0,
    headDx = 0,
    headDy = 0,
    earDy = 0,
    eye = "open",
    mouth = "smile",
    arms = "rest", // "rest" | "up" | "out" | "waveL" | "waveR" | "back"
    legs = "stand", // "stand" | "squat" | "tuck" | "dangleL" | "dangleR" | "flailA" | "flailB"
    bodyW = 12,
    bodyH = 8,
    shadowW = 6,
    showShadow = true,
    sparkles = [],
  } = opts;

  const g = new ArtGrid();
  const bx = cx - Math.floor(bodyW / 2);
  const by = 20 + dy;

  // Legs
  if (legs === "stand") {
    g.rect(cx - 5, Math.min(27 + dy, ART_BASELINE_Y - 3), 3, 3, PAL.FUR);
    g.rect(cx + 2, Math.min(27 + dy, ART_BASELINE_Y - 3), 3, 3, PAL.FUR);
    g.px(cx - 4, Math.min(29 + dy, ART_BASELINE_Y - 1), PAL.FUR_SHADE);
    g.px(cx + 3, Math.min(29 + dy, ART_BASELINE_Y - 1), PAL.FUR_SHADE);
  } else if (legs === "squat") {
    g.rect(cx - 6, ART_BASELINE_Y - 2, 4, 2, PAL.FUR);
    g.rect(cx + 2, ART_BASELINE_Y - 2, 4, 2, PAL.FUR);
  } else if (legs === "tuck") {
    g.rect(cx - 5, by + bodyH - 1, 3, 2, PAL.FUR);
    g.rect(cx + 2, by + bodyH - 1, 3, 2, PAL.FUR);
    g.px(cx - 4, by + bodyH, PAL.MUZZLE);
    g.px(cx + 3, by + bodyH, PAL.MUZZLE);
  } else if (legs === "dangleL") {
    g.rect(cx - 5, by + bodyH - 1, 3, 4, PAL.FUR);
    g.rect(cx + 2, by + bodyH - 1, 3, 3, PAL.FUR);
  } else if (legs === "dangleR") {
    g.rect(cx - 5, by + bodyH - 1, 3, 3, PAL.FUR);
    g.rect(cx + 2, by + bodyH - 1, 3, 4, PAL.FUR);
  } else if (legs === "flailA") {
    g.rect(cx - 6, by + bodyH - 1, 3, 3, PAL.FUR);
    g.rect(cx + 2, by + bodyH, 3, 2, PAL.FUR);
  } else if (legs === "flailB") {
    g.rect(cx - 5, by + bodyH, 3, 2, PAL.FUR);
    g.rect(cx + 3, by + bodyH - 1, 3, 3, PAL.FUR);
  }

  // Arms
  if (arms === "rest") {
    g.rect(bx - 2, by + 1, 2, 4, PAL.FUR);
    g.rect(bx + bodyW, by + 1, 2, 4, PAL.FUR);
  } else if (arms === "back") {
    g.rect(bx - 2, by + 2, 2, 3, PAL.FUR_SHADE);
    g.rect(bx + bodyW, by + 2, 2, 3, PAL.FUR_SHADE);
  } else if (arms === "up") {
    g.rect(bx - 2, by - 2, 2, 4, PAL.FUR);
    g.rect(bx + bodyW, by - 2, 2, 4, PAL.FUR);
  } else if (arms === "out") {
    g.rect(bx - 3, by + 1, 3, 2, PAL.FUR);
    g.rect(bx + bodyW, by + 1, 3, 2, PAL.FUR);
  } else if (arms === "waveL") {
    g.rect(bx - 2, by - 2, 2, 4, PAL.FUR);
    g.rect(bx + bodyW, by + 1, 2, 3, PAL.FUR);
  } else if (arms === "waveR") {
    g.rect(bx - 2, by + 1, 2, 3, PAL.FUR);
    g.rect(bx + bodyW, by - 2, 2, 4, PAL.FUR);
  }

  // Chubby body + cream belly
  g.roundedRect(bx, by, bodyW, bodyH, PAL.FUR);
  g.roundedRect(cx - 3, by + 1, 6, Math.max(4, bodyH - 2), PAL.CREAM);

  // Subtle 1px neck divider
  g.rect(cx - 4, by, 8, 1, PAL.FUR_SHADE);

  // Head
  drawFrontHead(g, cx + headDx, 15 + dy + headDy, { eye, mouth, earDy });

  g.outline(PAL.OUTLINE);

  // Tiny simple '+' sparkles (drawn clean outside outline)
  for (const sp of sparkles) {
    g.px(sp.x, sp.y, PAL.SPARKLE);
    if (sp.cross) {
      g.px(sp.x - 1, sp.y, PAL.SPARKLE);
      g.px(sp.x + 1, sp.y, PAL.SPARKLE);
      g.px(sp.x, sp.y - 1, PAL.SPARKLE);
      g.px(sp.x, sp.y + 1, PAL.SPARKLE);
    }
  }

  if (showShadow) {
    g.shadow(cx, ART_BASELINE_Y, shadowW);
  }

  return g;
}

// --- Side-profile Walk (6 clean chunky frames, facing RIGHT) ---
function drawWalkFrame(frame) {
  const steps = [
    { bob: 0, nearLegX: 3, nearLegY: 0, farLegX: -3, farLegY: 0, nearArmX: -2, farArmX: 2 },
    { bob: 1, nearLegX: 1, nearLegY: 0, farLegX: -1, farLegY: -1, nearArmX: -1, farArmX: 1 },
    { bob: 0, nearLegX: -1, nearLegY: -1, farLegX: 1, farLegY: 0, nearArmX: 1, farArmX: -1 },
    { bob: 0, nearLegX: -3, nearLegY: 0, farLegX: 3, farLegY: 0, nearArmX: 2, farArmX: -2 },
    { bob: 1, nearLegX: -1, nearLegY: -1, farLegX: 1, farLegY: 0, nearArmX: 1, farArmX: -1 },
    { bob: 0, nearLegX: 1, nearLegY: 0, farLegX: -1, farLegY: -1, nearArmX: -1, farArmX: 1 },
  ];
  const s = steps[frame];
  const g = new ArtGrid();
  const cx = 15;
  const by = 19 + s.bob;
  const hx = 17;
  const hy = 14 + s.bob;

  // Far ear (darker)
  g.roundedRect(hx + 2, hy - 6, 4, 4, PAL.FUR_SHADE);
  g.rect(hx + 3, hy - 5, 2, 2, PAL.MUZZLE);

  // Far arm & far leg (simple darker brown for unmistakable stride!)
  g.rect(cx + 3 + s.farArmX, by + 1, 2, 4, PAL.FUR_SHADE);
  g.rect(cx + s.farLegX, Math.min(26 + s.farLegY, ART_BASELINE_Y - 3), 3, 4, PAL.FUR_SHADE);

  // Cute round little bear puff tail
  g.rect(cx - 7, by + 4, 2, 2, PAL.FUR);

  // Chubby side torso + front cream belly
  g.roundedRect(cx - 5, by, 11, 8, PAL.FUR);
  g.rect(cx + 2, by + 1, 4, 5, PAL.CREAM);
  g.px(cx + 5, by + 1, PAL.FUR);
  g.px(cx + 5, by + 5, PAL.FUR);

  // Near leg (foreground, crisp stride separation)
  g.rect(cx - 1 + s.nearLegX, Math.min(26 + s.nearLegY, ART_BASELINE_Y - 3), 3, 4, PAL.FUR);

  // Near arm swinging in front with clean 1px separation
  g.rect(cx - 1 + s.nearArmX, by + 1, 3, 4, PAL.FUR_SHADE);
  g.rect(cx - 1 + s.nearArmX, by + 1, 2, 4, PAL.FUR);

  // Side-3/4 head facing right
  g.roundedRect(hx - 6, hy - 4, 12, 10, PAL.FUR);
  // Near ear (foreground)
  g.roundedRect(hx - 5, hy - 6, 4, 4, PAL.FUR);
  g.rect(hx - 4, hy - 5, 2, 2, PAL.CREAM);

  // Cute compact rounded beige bear muzzle (not beak-like!)
  g.rect(hx + 3, hy + 1, 4, 3, PAL.MUZZLE);
  g.px(hx + 6, hy + 1, PAL.INK); // cute button nose
  g.px(hx + 5, hy + 3, PAL.OUTLINE); // tiny friendly smile

  // Single crisp side eye + rosy cheek
  g.rect(hx + 2, hy - 1, 1, 2, PAL.INK);
  g.px(hx, hy + 2, PAL.BLUSH);

  g.outline(PAL.OUTLINE);
  g.shadow(cx + 1, ART_BASELINE_Y, 6);
  return g;
}

// --- Simple Cozy Sit (6 frames: 0-1 transition, 2-5 relaxed loop with foot swing) ---
function drawSitFrame(frame) {
  if (frame === 0) return drawFrontBear({ dy: 0 });
  if (frame === 1) return drawFrontBear({ dy: 2, legs: "squat", bodyW: 14, bodyH: 7 });

  const states = [
    { headDy: 0, lFoot: -1, rFoot: 0, eye: "open" },
    { headDy: -1, lFoot: 0, rFoot: 0, eye: "open" },
    { headDy: 0, lFoot: 0, rFoot: -1, eye: "blink" },
    { headDy: 0, lFoot: 0, rFoot: 0, eye: "open" },
  ];
  const s = states[frame - 2];
  const g = new ArtGrid();
  const cx = 16;

  // Seated round lower torso flush on baseline
  g.roundedRect(cx - 6, 22, 12, 8, PAL.FUR);
  g.roundedRect(cx - 3, 23, 6, 5, PAL.CREAM);

  // Relaxed arms resting at sides
  g.rect(cx - 8, 23, 2, 4, PAL.FUR);
  g.rect(cx + 6, 23, 2, 4, PAL.FUR);

  // Cute seated paws sticking forward with tiny beige paw pads!
  g.roundedRect(cx - 7, 26 + s.lFoot, 4, 4, PAL.FUR);
  g.rect(cx - 6, 27 + s.lFoot, 2, 2, PAL.MUZZLE);
  g.roundedRect(cx + 3, 26 + s.rFoot, 4, 4, PAL.FUR);
  g.rect(cx + 4, 27 + s.rFoot, 2, 2, PAL.MUZZLE);

  // Neck shade + head
  g.rect(cx - 4, 22, 8, 1, PAL.FUR_SHADE);
  drawFrontHead(g, cx, 17 + s.headDy, { eye: s.eye, mouth: "smile" });

  g.outline(PAL.OUTLINE);
  g.shadow(cx, ART_BASELINE_Y, 7);
  return g;
}

// --- Simple Cozy Sleep (6 frames loafing + breathing) ---
function drawSleepFrame(frame) {
  const breath = [0, 0, 1, 1, 0, 0][frame];
  const g = new ArtGrid();

  // Curled cozy round back resting along baseline y = 29
  g.roundedRect(6, 22 - breath, 13, 8 + breath, PAL.FUR);
  // Subtle cream tummy peek
  g.rect(10, 28, 5, 2, PAL.CREAM);
  // Little puff tail on left
  g.rect(5, 26, 2, 2, PAL.FUR);

  // Cozy head resting on front paws (right side)
  const hx = 21;
  const hy = 24;
  g.roundedRect(hx - 5, hy - 4, 10, 8, PAL.FUR);
  // Cute ears
  g.roundedRect(hx - 4, hy - 6, 4, 3, PAL.FUR);
  g.px(hx - 3, hy - 5, PAL.CREAM);
  g.roundedRect(hx + 2, hy - 6, 3, 3, PAL.FUR_SHADE);

  // Snout + closed peaceful eyes + blush
  g.rect(hx + 3, hy, 4, 3, PAL.MUZZLE);
  g.px(hx + 6, hy, PAL.INK);
  g.rect(hx, hy, 2, 1, PAL.INK); // peaceful closed eye
  g.px(hx - 1, hy + 2, PAL.BLUSH);

  // Front paw tucked under chin
  g.rect(hx + 1, 28, 4, 2, PAL.FUR);

  g.outline(PAL.OUTLINE);
  g.shadow(16, ART_BASELINE_Y, 11);
  return g;
}

// --- Separate Optional Sleep Zzz Overlay (3 crisp frames on 32x32) ---
function drawSleepZzzFrame(frame) {
  const g = new ArtGrid();

  function drawZ(x, y) {
    const fg = new ArtGrid();
    // Crisp unmistakable 4x4 pixel 'Z'
    fg.rect(x, y, 4, 1, PAL.ZZZ_FILL);
    fg.px(x + 2, y + 1, PAL.ZZZ_FILL);
    fg.px(x + 1, y + 2, PAL.ZZZ_FILL);
    fg.rect(x, y + 3, 4, 1, PAL.ZZZ_FILL);
    fg.outline(PAL.OUTLINE);
    g.blit(fg);
  }

  if (frame === 0) {
    drawZ(23, 14);
  } else if (frame === 1) {
    drawZ(22, 14);
    drawZ(25, 8);
  } else {
    drawZ(23, 12);
    drawZ(26, 6);
  }
  return g;
}

// --- Jump (6 frames: anticipation -> takeoff -> apex -> descend -> landing -> recovery) ---
function drawJumpFrame(frame) {
  const specs = [
    { dy: 2, bodyW: 14, bodyH: 7, arms: "back", legs: "squat", eye: "open", mouth: "smile", shadowW: 7 },
    { dy: -3, bodyW: 12, bodyH: 8, arms: "up", legs: "stand", eye: "wide", mouth: "open", shadowW: 5 },
    { dy: -6, bodyW: 12, bodyH: 8, arms: "up", legs: "tuck", eye: "happy", mouth: "open", shadowW: 3 },
    { dy: -3, bodyW: 12, bodyH: 8, arms: "out", legs: "tuck", eye: "open", mouth: "smile", shadowW: 5 },
    { dy: 2, bodyW: 14, bodyH: 7, arms: "out", legs: "squat", eye: "blink", mouth: "smile", shadowW: 7 },
    { dy: 0, bodyW: 12, bodyH: 8, arms: "rest", legs: "stand", eye: "open", mouth: "smile", shadowW: 6 },
  ];
  return drawFrontBear(specs[frame]);
}

// --- Happy (6 frames: bouncy joyful celebration + simple pixel sparkles) ---
function drawHappyFrame(frame) {
  const specs = [
    { dy: 1, arms: "waveL", legs: "squat", eye: "happy", mouth: "open", shadowW: 6, sparkles: [{ x: 6, y: 7, cross: false }] },
    { dy: -2, arms: "up", legs: "tuck", eye: "happy", mouth: "open", shadowW: 4, sparkles: [{ x: 6, y: 6, cross: true }, { x: 26, y: 8, cross: false }] },
    { dy: -1, arms: "waveR", legs: "tuck", eye: "happy", mouth: "open", shadowW: 5, sparkles: [{ x: 26, y: 6, cross: true }] },
    { dy: 1, arms: "out", legs: "squat", eye: "happy", mouth: "smile", shadowW: 6, sparkles: [{ x: 7, y: 8, cross: false }] },
    { dy: -2, arms: "waveL", legs: "tuck", eye: "happy", mouth: "open", shadowW: 4, sparkles: [{ x: 6, y: 6, cross: true }, { x: 25, y: 7, cross: false }] },
    { dy: 0, arms: "waveR", legs: "stand", eye: "happy", mouth: "smile", shadowW: 6, sparkles: [{ x: 26, y: 7, cross: false }] },
  ];
  return drawFrontBear(specs[frame]);
}

// --- Drag / Picked-up Dangling Pose (4 cute frames kicking little feet in mid-air!) ---
function drawDragFrame(frame) {
  const specs = [
    { dy: -2, earDy: 0, arms: "out", legs: "dangleL", eye: "wide", mouth: "surprised", showShadow: false },
    { dy: -2, earDy: -1, arms: "up", legs: "dangleR", eye: "wide", mouth: "surprised", showShadow: false },
    { dy: -2, earDy: 0, arms: "out", legs: "dangleL", eye: "open", mouth: "surprised", showShadow: false },
    { dy: -2, earDy: -1, arms: "up", legs: "dangleR", eye: "wide", mouth: "surprised", showShadow: false },
  ];
  return drawFrontBear(specs[frame]);
}

// --- Falling Pose (2 frames flailing paws while dropping back to taskbar!) ---
function drawFallFrame(frame) {
  const specs = [
    { dy: -2, arms: "up", legs: "flailA", eye: "wide", mouth: "surprised", showShadow: false },
    { dy: -2, arms: "out", legs: "flailB", eye: "wide", mouth: "surprised", showShadow: false },
  ];
  return drawFrontBear(specs[frame]);
}

// --- Minimal PNG Encoder ---
function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) {
    c ^= buf[i];
    for (let k = 0; k < 8; k++) {
      c = (c >>> 1) ^ (0xedb88320 & -(c & 1));
    }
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
  const height = FRAME_SIZE;
  const out = new Uint8Array(width * height * 4);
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
  return { width, height, data: out, frames64: upscaled };
}

function validateAndMeasure(name, frames64, options = {}) {
  const { allowAirborne = false, isOverlay = false } = options;
  const allowed = new Set(Object.values(PAL).map((h) => h.toUpperCase()));
  const issues = [];
  let minX = FRAME_SIZE, minY = FRAME_SIZE, maxX = -1, maxY = -1;

  frames64.forEach((f, idx) => {
    let fMaxY = -1;
    for (let y = 0; y < FRAME_SIZE; y++) {
      for (let x = 0; x < FRAME_SIZE; x++) {
        const i = (y * FRAME_SIZE + x) * 4;
        const a = f.data[i + 3];
        if (a !== 255) continue;
        if (x === 0 || x === FRAME_SIZE - 1 || y === 0 || y === FRAME_SIZE - 1) {
          issues.push(`${name}[${idx}]: clipped opaque pixel at (${x},${y})`);
        }
        const hex =
          "#" +
          [f.data[i], f.data[i + 1], f.data[i + 2]]
            .map((v) => v.toString(16).padStart(2, "0"))
            .join("")
            .toUpperCase();
        if (!allowed.has(hex)) {
          issues.push(`${name}[${idx}]: off-palette color ${hex}`);
        }
        if (x < minX) minX = x;
        if (x > maxX) maxX = x;
        if (y < minY) minY = y;
        if (y > maxY) maxY = y;
        if (y > fMaxY) fMaxY = y;
      }
    }
    if (!isOverlay && !allowAirborne && Math.abs(fMaxY - BASELINE_Y) > 2) {
      issues.push(`${name}[${idx}]: baseline drift maxY=${fMaxY}`);
    }
  });

  if (issues.length > 0) {
    throw new Error(`Validation failed for ${name}:\n${issues.join("\n")}`);
  }
  return {
    name,
    frameCount: frames64.length,
    bounds: { x: minX, y: minY, width: maxX - minX + 1, height: maxY - minY + 1 },
  };
}

// --- Generate All Simple Chunky Sprite Sheets ---
const masterArt = drawFrontBear({ dy: 0 });
const idleArt = [
  drawFrontBear({ dy: 0, headDy: 0, eye: "open" }),
  drawFrontBear({ dy: 0, headDy: -1, eye: "open" }),
  drawFrontBear({ dy: 0, headDy: -1, earDy: -1, eye: "open" }),
  drawFrontBear({ dy: 0, headDy: 0, eye: "open" }),
  drawFrontBear({ dy: 0, headDy: 0, eye: "blink" }),
  drawFrontBear({ dy: 0, headDy: 0, eye: "open" }),
];
const walkArt = Array.from({ length: 6 }, (_, i) => drawWalkFrame(i));
const sitArt = Array.from({ length: 6 }, (_, i) => drawSitFrame(i));
const sleepArt = Array.from({ length: 6 }, (_, i) => drawSleepFrame(i));
const sleepZzzArt = Array.from({ length: 3 }, (_, i) => drawSleepZzzFrame(i));
const jumpArt = Array.from({ length: 6 }, (_, i) => drawJumpFrame(i));
const happyArt = Array.from({ length: 6 }, (_, i) => drawHappyFrame(i));
const dragArt = Array.from({ length: 4 }, (_, i) => drawDragFrame(i));
const fallArt = Array.from({ length: 2 }, (_, i) => drawFallFrame(i));

const master64 = masterArt.upscale(EXPORT_SCALE);
validateAndMeasure("master", [master64]);
writePng(path.join(ASSETS_ROOT, "master", "little-bear-master.png"), FRAME_SIZE, FRAME_SIZE, master64.data);

const specs = [
  { dir: "idle", file: "idle-sheet.png", art: idleArt, fps: 4, loop: true },
  { dir: "walk", file: "walk-sheet.png", art: walkArt, fps: 8, loop: true },
  { dir: "sit", file: "sit-sheet.png", art: sitArt, fps: 4.5, loop: true, loopStartFrame: 2 },
  { dir: "sleep", file: "sleep-sheet.png", art: sleepArt, fps: 3.5, loop: true },
  { dir: "jump", file: "jump-sheet.png", art: jumpArt, fps: 10, loop: false, allowAirborne: true },
  { dir: "happy", file: "happy-sheet.png", art: happyArt, fps: 7, loop: true, allowAirborne: true },
  { dir: "drag", file: "drag-sheet.png", art: dragArt, fps: 7, loop: true, allowAirborne: true },
  { dir: "fall", file: "fall-sheet.png", art: fallArt, fps: 10, loop: true, allowAirborne: true },
];

const results = [];
for (const s of specs) {
  const sheet = composeSheet64(s.art);
  const v = validateAndMeasure(s.dir, sheet.frames64, { allowAirborne: Boolean(s.allowAirborne) });
  results.push(v);
  writePng(path.join(ASSETS_ROOT, s.dir, s.file), sheet.width, sheet.height, sheet.data);
  fs.writeFileSync(
    path.join(ASSETS_ROOT, s.dir, `${s.dir}.json`),
    JSON.stringify(
      {
        animation: s.dir,
        image: s.file,
        artGrid: ART_SIZE,
        frameWidth: FRAME_SIZE,
        frameHeight: FRAME_SIZE,
        frameCount: s.art.length,
        baselineY: BASELINE_Y,
        fps: s.fps,
        loop: s.loop,
        ...(s.loopStartFrame !== undefined ? { loopStartFrame: s.loopStartFrame } : {}),
        bounds: v.bounds,
      },
      null,
      2
    ) + "\n"
  );
}

const zzzSheet = composeSheet64(sleepZzzArt);
results.push(validateAndMeasure("sleep-zzz", zzzSheet.frames64, { isOverlay: true }));
writePng(path.join(ASSETS_ROOT, "sleep", "zzz-overlay.png"), zzzSheet.width, zzzSheet.height, zzzSheet.data);

console.log("=== Simple Chunky Little Bear (32x32 -> 64x64) Validation PASSED ===");
for (const r of results) {
  console.log(
    `${r.name.padEnd(10)} | frames=${String(r.frameCount).padEnd(2)} | bounds=(${r.bounds.x},${r.bounds.y},${r.bounds.width}x${r.bounds.height})`
  );
}

// Visual contact sheet preview (3x zoom of 64x64)
if (PREVIEW_OUT) {
  const ZOOM = 3;
  const CELL = FRAME_SIZE * ZOOM;
  const PAD = 6;
  const rows = [
    { art: [masterArt] },
    { art: idleArt },
    { art: walkArt },
    { art: sitArt },
    {
      art: sleepArt.map((f, i) => {
        const comb = new ArtGrid();
        comb.blit(f);
        comb.blit(sleepZzzArt[i % sleepZzzArt.length]);
        return comb;
      }),
    },
    { art: jumpArt },
    { art: happyArt },
    { art: [...dragArt, ...fallArt] },
  ];
  const maxCols = Math.max(...rows.map((r) => r.art.length));
  const outW = maxCols * (CELL + PAD) + PAD;
  const outH = rows.length * (CELL + PAD) + PAD;
  const rgba = new Uint8Array(outW * outH * 4);

  for (let y = 0; y < outH; y++) {
    for (let x = 0; x < outW; x++) {
      const dark = ((Math.floor(x / 8) + Math.floor(y / 8)) % 2) === 0;
      const c = dark ? [44, 48, 58] : [54, 59, 72];
      const i = (y * outW + x) * 4;
      rgba[i] = c[0];
      rgba[i + 1] = c[1];
      rgba[i + 2] = c[2];
      rgba[i + 3] = 255;
    }
  }

  rows.forEach((row, rIdx) => {
    row.art.forEach((artFrame, cIdx) => {
      const f64 = artFrame.upscale(EXPORT_SCALE);
      const ox = PAD + cIdx * (CELL + PAD);
      const oy = PAD + rIdx * (CELL + PAD);
      // Baseline guide
      for (let gx = 0; gx < CELL; gx++) {
        const gi = ((oy + BASELINE_Y * ZOOM) * outW + (ox + gx)) * 4;
        rgba[gi] = 88;
        rgba[gi + 1] = 104;
        rgba[gi + 2] = 132;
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
                rgba[di] = r;
                rgba[di + 1] = g;
                rgba[di + 2] = b;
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
