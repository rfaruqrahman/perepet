import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const PROJECT_ROOT = path.resolve(__dirname, "..");
const ASSETS_BASE = path.join(PROJECT_ROOT, "src", "assets", "ocean");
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

const WHALE_PAL = {
  ...SHARED,
  BLUE: "#4E8CD4",    // Ocean blue whale
  BLUE_HI: "#84BAFA", // Highlight
  BLUE_DK: "#3262A3", // Shade
  BELLY: "#F2F6FC",   // Ribbed cream-white belly
  RIB: "#B8CCE3",     // Belly groove lines
  SPOUT: "#9CE3FF",   // Water spout spray!
};

const OCTOPUS_PAL = {
  ...SHARED,
  BODY: "#F57C8C",    // Cheerful coral-pink octopus
  BODY_HI: "#FFA8B5", // Dome shine
  BODY_DK: "#C94D63", // Shade
  SPOT: "#FFD4DC",    // Cute head freckles & suckers
};

const SHARK_PAL = {
  ...SHARED,
  BODY: "#6F94B8",    // Cozy slate-blue chibi shark
  BODY_HI: "#9BBCE0", // Highlight
  BODY_DK: "#496A8C", // Shade
  BELLY: "#F7FAFC",   // Crisp white shark belly
  GILL: "#496A8C",    // Gill lines
};

const JELLY_PAL = {
  ...SHARED,
  BELL: "#C59CF5",    // Pastel glowing lavender bell
  BELL_HI: "#E9D6FF", // Translucent shine
  BELL_DK: "#8F65C7", // Inner bell rim
  TENT: "#F7B5E8",    // Trailing pastel pink ribbons
};

const CRAB_PAL = {
  ...SHARED,
  SHELL: "#EB4F3D",   // Bright cherry-tomato crab!
  SHELL_HI: "#FF856E",// Shell shine
  SHELL_DK: "#B52D22",// Deep red shade
  BELLY: "#FFE3B8",   // Warm cream underside
};

const SEAL_PAL = {
  ...SHARED,
  FUR: "#F5F8FA",     // Snowy harp-seal pup white
  FUR_HI: "#FFFFFF",  // Highlight
  FUR_DK: "#CBD8E3",  // Soft cool silver shade
  NOSE: "#38282B",    // Glossy button nose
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
// 1. WHALE — Plump royal-blue whale with ribbed belly, tail fluke & water spout!
// ============================================================================
function drawWhale(opts = {}) {
  const {
    facing = "front", dy = 0, sit = false, sleep = false,
    eye = "open", mouth = "normal", legs = "stand", spout = true,
    sparkle = false, showShadow = true,
  } = opts;
  const g = new ArtGrid();
  const P = WHALE_PAL;

  if (sleep) {
    const by = 20 + dy;
    const sh = 30 - by;
    g.rect(5, by + 3, 4, 3, P.BLUE_DK); g.rect(4, by + 1, 3, 3, P.BLUE);
    g.roundedRect(8, by, 17, sh, P.BLUE);
    g.rect(9, by + sh - 3, 15, 3, P.BELLY);
    g.rect(19, by + 3, 2, 1, P.INK);
    g.px(22, by + 5, P.BLUSH);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 9);
    return g;
  }

  if (facing === "side") {
    const by = 16 + dy;
    // Iconic water spout fountain!
    if (spout) {
      g.rect(16, by - 4, 2, 4, P.SPOUT);
      g.rect(13, by - 5, 3, 2, P.SPOUT);
      g.rect(18, by - 5, 3, 2, P.SPOUT);
    }
    // Whale tail fluke on left (swishes on walk!)
    const tailY = legs === "walkA" ? by + 3 : by + 5;
    g.rect(6, tailY + 3, 4, 3, P.BLUE_DK);
    g.rect(4, tailY, 3, 4, P.BLUE);
    g.rect(4, tailY + 5, 3, 3, P.BLUE_DK);
    // Big plump whale body + ribbed cream underside!
    g.roundedRect(9, by, 16, 14, P.BLUE);
    g.rect(11, by + 1, 11, 2, P.BLUE_HI);
    g.rect(10, by + 10, 14, 4, P.BELLY);
    g.px(13, by + 11, P.RIB); g.px(16, by + 11, P.RIB); g.px(19, by + 11, P.RIB);
    // Cute side flipper + eye + wide whale smile!
    g.rect(13, by + 9, 4, 3, P.BLUE_DK);
    g.rect(20, by + 5, 2, 2, P.INK); g.px(20, by + 5, P.WHITE);
    g.px(19, by + 8, P.BLUSH);
    g.rect(21, by + 9, 4, 1, P.INK);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 9);
    return g;
  }

  const by = (sit ? 17 : 16) + dy;
  const bh = Math.min(14, 30 - by);

  // 1. Iconic twin-fountain water spout on top of head!
  if (spout) {
    g.rect(15, by - 4, 2, 4, P.SPOUT);
    g.rect(12, by - 5, 3, 2, P.SPOUT);
    g.rect(17, by - 5, 3, 2, P.SPOUT);
    g.px(13, by - 5, P.WHITE); g.px(18, by - 5, P.WHITE);
  }

  // 2. Plump round blue whale body + cute flippers!
  g.roundedRect(7, by, 18, bh, P.BLUE);
  g.rect(10, by + 1, 12, 2, P.BLUE_HI);
  g.rect(9, by + bh - 4, 14, 4, P.BELLY);
  g.px(12, by + bh - 2, P.RIB); g.px(16, by + bh - 2, P.RIB); g.px(20, by + bh - 2, P.RIB);

  // Side flippers
  const fY = legs === "flailA" ? by + 5 : by + 8;
  g.rect(4, fY, 3, 3, P.BLUE_DK);
  g.rect(25, fY, 3, 3, P.BLUE_DK);

  // 3. Wide-set cute whale eyes + big gentle smile!
  drawShinyEyes(g, 9, 21, by + 5, eye);
  g.px(9, by + 8, P.BLUSH); g.px(22, by + 8, P.BLUSH);
  if (mouth === "happy") {
    g.rect(13, by + 7, 6, 2, P.BLUSH);
    g.rect(13, by + 7, 6, 1, P.INK);
  } else if (mouth === "surprised") {
    g.rect(15, by + 7, 2, 2, P.INK);
  } else {
    g.rect(13, by + 8, 6, 1, P.INK);
    g.px(12, by + 7, P.INK); g.px(19, by + 7, P.INK);
  }

  g.outline(P.OUTLINE);
  if (sparkle) drawSparkles(g, by - 5);
  if (showShadow) g.shadow(16, ART_BASELINE_Y, 9);
  return g;
}

// ============================================================================
// 2. OCTOPUS — Plump coral-pink octopus with big dome head & bouncy curled tentacles!
// ============================================================================
function drawOctopus(opts = {}) {
  const {
    facing = "front", dy = 0, sit = false, sleep = false,
    eye = "open", mouth = "normal", legs = "stand",
    sparkle = false, showShadow = true,
  } = opts;
  const g = new ArtGrid();
  const P = OCTOPUS_PAL;

  if (sleep) {
    const by = 20 + dy;
    const sh = 30 - by;
    g.roundedRect(8, by, 16, sh, P.BODY);
    g.rect(10, by + 1, 6, 2, P.BODY_HI);
    g.rect(9, by + sh - 2, 14, 2, P.SPOT);
    g.rect(12, by + 5, 2, 1, P.INK); g.rect(18, by + 5, 2, 1, P.INK);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 8);
    return g;
  }

  if (facing === "side") {
    const by = 14 + dy;
    g.roundedRect(9, by, 14, 12, P.BODY);
    g.rect(11, by + 1, 6, 2, P.BODY_HI);
    g.px(12, by + 4, P.SPOT); g.px(14, by + 3, P.SPOT);
    g.rect(19, by + 5, 2, 2, P.INK); g.px(19, by + 5, P.WHITE);
    g.px(18, by + 8, P.BLUSH);
    g.px(21, by + 8, P.INK); // Cute 'o' octopus mouth
    const s = legs === "walkA" ? 1 : 0;
    g.rect(7, by + 12, 3, 3 + s, P.BODY);  g.px(8, by + 14, P.SPOT);
    g.rect(12, by + 12, 3, 4 - s, P.BODY); g.px(13, by + 14, P.SPOT);
    g.rect(17, by + 12, 3, 3 + s, P.BODY); g.px(18, by + 14, P.SPOT);
    g.rect(21, by + 11, 3, 3, P.BODY_DK);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 8);
    return g;
  }

  const by = (sit ? 15 : 14) + dy;
  const fy = dy < 0 ? 26 + dy : 26;

  // Big round glossy dome head
  g.roundedRect(9, by, 14, 12, P.BODY);
  g.rect(11, by + 1, 6, 2, P.BODY_HI);
  g.px(20, by + 2, P.SPOT); g.px(19, by + 3, P.SPOT);

  // Cute shiny eyes + rosy cheeks + signature round 'o' mouth!
  drawShinyEyes(g, 11, 19, by + 5, eye);
  g.px(10, by + 8, P.BLUSH); g.px(21, by + 8, P.BLUSH);
  if (mouth === "happy") {
    g.rect(14, by + 8, 4, 2, P.BODY_DK);
    g.rect(14, by + 8, 4, 1, P.INK);
  } else {
    g.rect(15, by + 8, 2, 2, P.BODY_DK); g.px(15, by + 8, P.INK);
  }

  // Bouncy curled tentacles
  if (sit) {
    g.rect(6, 27, 4, 3, P.BODY);  g.px(7, 29, P.SPOT);
    g.rect(11, 27, 4, 3, P.BODY); g.px(12, 29, P.SPOT);
    g.rect(17, 27, 4, 3, P.BODY); g.px(19, 29, P.SPOT);
    g.rect(22, 27, 4, 3, P.BODY); g.px(24, 29, P.SPOT);
  } else if (legs === "flailA" || legs === "flailB") {
    const f = legs === "flailA" ? 0 : 1;
    g.rect(6, fy + f, 4, 3, P.BODY);
    g.rect(12, fy + 1 - f, 3, 3, P.BODY);
    g.rect(17, fy + f, 3, 3, P.BODY);
    g.rect(22, fy + 1 - f, 4, 3, P.BODY);
  } else {
    g.rect(6, fy, 4, 4, P.BODY);  g.px(7, fy + 3, P.SPOT);
    g.rect(12, fy, 3, 4, P.BODY); g.px(13, fy + 3, P.SPOT);
    g.rect(17, fy, 3, 4, P.BODY); g.px(18, fy + 3, P.SPOT);
    g.rect(22, fy, 4, 4, P.BODY); g.px(24, fy + 3, P.SPOT);
  }

  g.outline(P.OUTLINE);
  if (sparkle) drawSparkles(g, by - 4);
  if (showShadow) g.shadow(16, ART_BASELINE_Y, 8);
  return g;
}

// ============================================================================
// 3. SHARK — Chubby slate-blue chibi shark with dorsal fin & friendly toothy grin!
// ============================================================================
function drawShark(opts = {}) {
  const {
    facing = "front", dy = 0, sit = false, sleep = false,
    eye = "open", mouth = "normal", legs = "stand",
    sparkle = false, showShadow = true,
  } = opts;
  const g = new ArtGrid();
  const P = SHARK_PAL;

  if (sleep) {
    const by = 21 + dy;
    const sh = 30 - by;
    g.rect(5, by + 2, 4, 4, P.BODY_DK);
    g.rect(13, by - 3, 4, 3, P.BODY); // Dorsal fin sticking up even while napping!
    g.roundedRect(8, by, 16, sh, P.BODY);
    g.rect(10, by + sh - 3, 13, 3, P.BELLY);
    g.rect(19, by + 3, 2, 1, P.INK);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 9);
    return g;
  }

  if (facing === "side") {
    const by = 14 + dy;
    // Shark tail fin swishing left!
    g.rect(5, by + 7, 5, 4, P.BODY_DK);
    g.rect(4, by + 4, 3, 4, P.BODY);
    g.rect(4, by + 10, 3, 4, P.BODY_DK);
    // Iconic triangular DORSAL FIN on top!
    g.rect(13, by - 3, 4, 4, P.BODY); g.rect(12, by - 4, 2, 2, P.BODY);
    // Plump shark body + crisp white belly + gills + toothy smile!
    g.roundedRect(9, by + 1, 16, 13, P.BODY);
    g.rect(11, by + 2, 10, 2, P.BODY_HI);
    g.rect(11, by + 9, 13, 5, P.BELLY);
    g.px(15, by + 6, P.GILL); g.px(15, by + 7, P.GILL);
    g.px(17, by + 6, P.GILL); g.px(17, by + 7, P.GILL);
    g.rect(20, by + 4, 2, 2, P.INK); g.px(20, by + 4, P.WHITE);
    g.rect(20, by + 8, 5, 2, P.INK);
    g.px(21, by + 8, P.WHITE); g.px(23, by + 8, P.WHITE); // Cute zigzag shark teeth!
    // Pectoral fins walking!
    const fs = legs === "walkA" ? 0 : 1;
    g.rect(12 + fs, by + 12, 4, 4, P.BODY_DK);
    g.rect(18 - fs, by + 12, 4, 4, P.BODY);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 8);
    return g;
  }

  const by = (sit ? 15 : 14) + dy;
  const fy = dy < 0 ? 27 + dy : 27;

  // 1. Iconic tall shark DORSAL FIN right on top!
  g.rect(14, by - 4, 4, 4, P.BODY);
  g.rect(15, by - 5, 3, 2, P.BODY_HI);

  // 2. Plump slate-blue chibi shark torso + white belly + side fins!
  g.roundedRect(9, by, 14, 14, P.BODY);
  g.rect(11, by + 1, 10, 2, P.BODY_HI);
  g.roundedRect(11, by + 7, 10, 7, P.BELLY);

  const finY = legs === "flailA" ? by + 5 : by + 8;
  g.rect(5, finY, 4, 4, P.BODY_DK);
  g.rect(23, finY, 4, 4, P.BODY_DK);

  // 3. Cute shiny eyes + friendly toothy white grin!
  drawShinyEyes(g, 11, 19, by + 4, eye);
  g.px(10, by + 6, P.BLUSH); g.px(21, by + 6, P.BLUSH);
  if (mouth === "surprised") {
    g.rect(14, by + 7, 4, 3, P.INK);
    g.px(15, by + 7, P.WHITE); g.px(16, by + 7, P.WHITE);
  } else {
    g.rect(13, by + 7, 6, 2, P.INK);
    g.px(13, by + 7, P.WHITE); g.px(15, by + 7, P.WHITE); g.px(17, by + 7, P.WHITE);
  }

  // 4. Little stubby chubby shark legs/tail-base
  if (sit) {
    g.rect(10, 28, 4, 2, P.BODY_DK);
    g.rect(18, 28, 4, 2, P.BODY_DK);
  } else if (legs === "flailA" || legs === "flailB") {
    const f = legs === "flailA" ? 0 : 1;
    g.rect(11, fy + f, 3, 2, P.BODY);
    g.rect(18, fy + 1 - f, 3, 2, P.BODY);
  } else {
    g.rect(11, fy, 3, 3, P.BODY);
    g.rect(18, fy, 3, 3, P.BODY);
  }

  g.outline(P.OUTLINE);
  if (sparkle) drawSparkles(g, by - 5);
  if (showShadow) g.shadow(16, ART_BASELINE_Y, 7);
  return g;
}

// ============================================================================
// 4. JELLYFISH — Pastel glowing lavender dome bell with wavy pink ribbons!
// ============================================================================
function drawJellyfish(opts = {}) {
  const {
    facing = "front", dy = 0, sit = false, sleep = false,
    eye = "open", mouth = "normal", legs = "stand",
    sparkle = false, showShadow = true,
  } = opts;
  const g = new ArtGrid();
  const P = JELLY_PAL;

  if (sleep) {
    const by = 20 + dy;
    const sh = 30 - by;
    g.roundedRect(8, by, 16, sh - 2, P.BELL);
    g.rect(10, by + 1, 6, 2, P.BELL_HI);
    g.rect(8, by + sh - 3, 16, 3, P.TENT);
    g.rect(12, by + 4, 2, 1, P.INK); g.rect(18, by + 4, 2, 1, P.INK);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 8);
    return g;
  }

  const by = (sit ? 14 : 13) + dy;
  const wave = legs === "walkA" || legs === "flailA" ? 1 : 0;

  // Glowing translucent mushroom-dome jellyfish bell!
  g.roundedRect(8, by, 16, 10, P.BELL);
  g.rect(10, by - 1, 12, 2, P.BELL);
  g.rect(10, by + 1, 5, 2, P.BELL_HI); g.px(10, by + 3, P.BELL_HI);
  // Scalloped bell rim
  g.rect(7, by + 9, 18, 2, P.BELL_DK);
  g.px(9, by + 10, P.TENT); g.px(14, by + 10, P.TENT); g.px(19, by + 10, P.TENT); g.px(23, by + 10, P.TENT);

  // Cute face inside the bell
  if (facing === "side") {
    g.rect(19, by + 4, 2, 2, P.INK); g.px(19, by + 4, P.WHITE);
    g.px(18, by + 7, P.BLUSH);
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
  }

  // Flowing wavy pastel pink tentacles reaching baseline cleanly (and lifting off on jump!)
  const ty = by + 11;
  const th = dy < -1 ? 5 : Math.max(3, 30 - ty);
  for (const bx of [9, 13, 17, 21]) {
    for (let r = 0; r < th; r++) {
      const wx = bx + (((r + wave + bx) % 2 === 0) ? 0 : 1);
      g.rect(wx, ty + r, 2, 1, r % 2 === 0 ? P.TENT : P.BELL_HI);
    }
  }

  g.outline(P.OUTLINE);
  if (sparkle) drawSparkles(g, by - 4);
  if (showShadow) g.shadow(16, ART_BASELINE_Y, 7);
  return g;
}

// ============================================================================
// 5. CRAB — Bright tomato-red crab with raised snapping pincers & scuttle legs!
// ============================================================================
function drawCrab(opts = {}) {
  const {
    facing = "front", dy = 0, sit = false, sleep = false,
    eye = "open", mouth = "normal", legs = "stand", arms = "rest",
    sparkle = false, showShadow = true,
  } = opts;
  const g = new ArtGrid();
  const P = CRAB_PAL;

  if (sleep) {
    const by = 21 + dy;
    const sh = 30 - by;
    g.roundedRect(7, by, 18, sh, P.SHELL);
    g.rect(10, by + 1, 8, 2, P.SHELL_HI);
    g.rect(9, by + sh - 3, 14, 3, P.BELLY);
    g.rect(11, by + 4, 2, 1, P.INK); g.rect(19, by + 4, 2, 1, P.INK);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 9);
    return g;
  }

  const by = (sit ? 18 : 17) + dy;
  const fy = dy < 0 ? 27 + dy : 27;

  // 1. Iconic big raised snapping CRAB CLAWS on left & right!
  const clawLift = (arms === "up" || legs === "walkA") ? -2 : 0;
  // Left pincer
  g.rect(6, by + 2 + clawLift, 3, 3, P.SHELL_DK);
  g.roundedRect(4, by - 3 + clawLift, 5, 5, P.SHELL);
  g.px(6, by - 3 + clawLift, P.OUTLINE); // Pincer notch!
  g.px(5, by - 2 + clawLift, P.SHELL_HI);
  // Right pincer
  g.rect(23, by + 2 + clawLift, 3, 3, P.SHELL_DK);
  g.roundedRect(23, by - 3 + clawLift, 5, 5, P.SHELL);
  g.px(25, by - 3 + clawLift, P.OUTLINE); // Pincer notch!
  g.px(24, by - 2 + clawLift, P.SHELL_HI);

  // 2. Cute stalked crab eyes poking above shell!
  g.rect(11, by - 3, 3, 3, P.SHELL);
  g.rect(18, by - 3, 3, 3, P.SHELL);
  if (eye === "open" || eye === "wide") {
    g.rect(11, by - 3, 2, 2, P.INK); g.px(11, by - 3, P.WHITE);
    g.rect(19, by - 3, 2, 2, P.INK); g.px(19, by - 3, P.WHITE);
  } else if (eye === "happy") {
    g.px(11, by - 2, P.INK); g.px(12, by - 3, P.INK);
    g.px(19, by - 3, P.INK); g.px(20, by - 2, P.INK);
  } else {
    g.rect(11, by - 2, 2, 1, P.INK);
    g.rect(19, by - 2, 2, 1, P.INK);
  }

  // 3. Wide plump bright-red crab body + warm cream belly!
  const bh = Math.min(10, 29 - by);
  g.roundedRect(8, by, 16, bh, P.SHELL);
  g.rect(10, by + 1, 10, 2, P.SHELL_HI);
  g.rect(10, by + bh - 3, 12, 3, P.BELLY);
  g.px(10, by + 4, P.BLUSH); g.px(21, by + 4, P.BLUSH);
  if (mouth === "happy") {
    g.rect(14, by + 4, 4, 2, P.SHELL_DK);
    g.rect(14, by + 4, 4, 1, P.INK);
  } else if (mouth === "surprised") {
    g.rect(15, by + 4, 2, 2, P.INK);
  } else {
    g.rect(14, by + 5, 4, 1, P.INK);
  }

  // 4. Scuttling crab legs! (Crab walks sideways naturally!)
  if (sit) {
    g.rect(8, 28, 3, 2, P.SHELL_DK);  g.rect(12, 28, 3, 2, P.SHELL_DK);
    g.rect(17, 28, 3, 2, P.SHELL_DK); g.rect(21, 28, 3, 2, P.SHELL_DK);
  } else if (legs === "walkA" || legs === "flailA") {
    g.rect(7, fy, 3, 3, P.SHELL_DK);      g.rect(12, fy - 1, 3, 3, P.SHELL);
    g.rect(17, fy, 3, 3, P.SHELL_DK);     g.rect(22, fy - 1, 3, 3, P.SHELL);
  } else if (legs === "walkB" || legs === "flailB") {
    g.rect(7, fy - 1, 3, 3, P.SHELL);     g.rect(12, fy, 3, 3, P.SHELL_DK);
    g.rect(17, fy - 1, 3, 3, P.SHELL);    g.rect(22, fy, 3, 3, P.SHELL_DK);
  } else {
    g.rect(8, fy, 3, 3, P.SHELL);  g.rect(12, fy, 3, 3, P.SHELL_DK);
    g.rect(17, fy, 3, 3, P.SHELL_DK); g.rect(21, fy, 3, 3, P.SHELL);
  }

  g.outline(P.OUTLINE);
  if (sparkle) drawSparkles(g, by - 5);
  if (showShadow) g.shadow(16, ART_BASELINE_Y, 8);
  return g;
}

// ============================================================================
// 6. SEAL — Plump snowy-white harp seal pup with glossy eyes, whiskers & flippers!
// ============================================================================
function drawSeal(opts = {}) {
  const {
    facing = "front", dy = 0, sit = false, sleep = false,
    eye = "open", mouth = "normal", legs = "stand",
    sparkle = false, showShadow = true,
  } = opts;
  const g = new ArtGrid();
  const P = SEAL_PAL;

  if (sleep) {
    const by = 21 + dy;
    const sh = 30 - by;
    g.rect(5, by + 4, 4, 3, P.FUR_DK);
    g.roundedRect(8, by, 16, sh, P.FUR);
    g.rect(10, by + 1, 9, 2, P.FUR_HI);
    g.rect(9, by + sh - 2, 14, 2, P.FUR_DK);
    g.rect(18, by + 3, 2, 1, P.INK);
    g.px(21, by + 5, P.BLUSH); g.px(22, by + 4, P.NOSE);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 9);
    return g;
  }

  if (facing === "side") {
    const by = 16 + dy;
    // Cute forked seal tail fin on left
    g.rect(5, by + 9, 5, 4, P.FUR_DK);
    g.rect(4, by + 7, 3, 4, P.FUR);
    // Plump blubbery snowy-white seal pup body!
    g.roundedRect(8, by + 5, 16, 9, P.FUR);
    g.rect(9, by + 12, 14, 2, P.FUR_DK);
    // Round seal head raised happily!
    g.roundedRect(15, by, 10, 9, P.FUR);
    g.rect(17, by + 1, 6, 2, P.FUR_HI);
    // Big glossy round black pup eye + cute button nose + blush!
    g.rect(20, by + 3, 2, 2, P.INK); g.px(20, by + 3, P.WHITE);
    g.rect(23, by + 5, 2, 1, P.NOSE);
    g.px(19, by + 6, P.BLUSH);
    // Bouncing flop flippers!
    const fx = legs === "walkA" ? 1 : 0;
    g.rect(14 + fx, by + 11, 5, 3, P.FUR_DK);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 9);
    return g;
  }

  const by = (sit ? 16 : 15) + dy;
  const bh = Math.min(15, 30 - by);

  // Plump rounded snowy seal pup body (classic tear-drop loaf silhouette!)
  g.roundedRect(9, by, 14, 9, P.FUR);
  g.rect(11, by + 1, 10, 2, P.FUR_HI);
  g.roundedRect(8, by + 7, 16, Math.max(6, bh - 7), P.FUR);
  g.rect(9, by + bh - 2, 14, 2, P.FUR_DK);

  // Cute stubby side flippers!
  const flipY = legs === "flailA" ? by + 7 : by + 10;
  g.rect(5, flipY, 3, 3, P.FUR_DK);
  g.rect(24, flipY, 3, 3, P.FUR_DK);

  // Huge glossy seal pup eyes + shiny black button nose + ':3' seal whiskers!
  drawShinyEyes(g, 11, 19, by + 3, eye);
  g.px(10, by + 6, P.BLUSH); g.px(21, by + 6, P.BLUSH);
  g.rect(15, by + 5, 2, 1, P.NOSE);
  if (mouth === "happy") {
    g.rect(14, by + 6, 4, 2, P.BLUSH);
    g.rect(14, by + 6, 4, 1, P.INK);
  } else if (mouth === "surprised") {
    g.rect(15, by + 6, 2, 2, P.INK);
  } else {
    g.px(14, by + 6, P.INK); g.px(17, by + 6, P.INK);
    g.px(15, by + 7, P.INK); g.px(16, by + 7, P.INK);
  }
  // Cute pixel whiskers!
  g.px(9, by + 5, P.FUR_DK); g.px(22, by + 5, P.FUR_DK);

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
    master: drawFn({ facing: "front" }),
    idle: [
      drawFn({ facing: "front", dy: 0 }),
      drawFn({ facing: "front", dy: 0 }),
      drawFn({ facing: "front", dy: 1 }),
      drawFn({ facing: "front", dy: 1 }),
      drawFn({ facing: "front", dy: 0, eye: "blink" }),
      drawFn({ facing: "front", dy: 0 }),
    ],
    walk: [
      drawFn({ facing: "side", dy: 0, legs: "walkA" }),
      drawFn({ facing: "side", dy: -1, legs: "stand" }),
      drawFn({ facing: "side", dy: 0, legs: "walkB" }),
      drawFn({ facing: "side", dy: 0, legs: "walkB" }),
      drawFn({ facing: "side", dy: -1, legs: "stand" }),
      drawFn({ facing: "side", dy: 0, legs: "walkA" }),
    ],
    sit: [
      drawFn({ facing: "front", dy: 0 }),
      drawFn({ facing: "front", dy: 1, sit: true }),
      drawFn({ facing: "front", dy: 0, sit: true }),
      drawFn({ facing: "front", dy: 0, sit: true, eye: "blink" }),
      drawFn({ facing: "front", dy: 0, sit: true }),
      drawFn({ facing: "front", dy: 1, sit: true }),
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
      drawFn({ facing: "front", dy: 1, eye: "blink" }),
      drawFn({ facing: "front", dy: -2, arms: "up", showShadow: false }),
      drawFn({ facing: "front", dy: -3, eye: "happy", mouth: "happy", arms: "up", showShadow: false }),
      drawFn({ facing: "front", dy: -2, arms: "up", showShadow: false }),
      drawFn({ facing: "front", dy: 1, eye: "happy" }),
      drawFn({ facing: "front", dy: 0 }),
    ],
    happy: [
      drawFn({ facing: "front", dy: 0, eye: "happy", mouth: "happy", arms: "up" }),
      drawFn({ facing: "front", dy: -2, eye: "happy", mouth: "happy", arms: "up", sparkle: true, showShadow: false }),
      drawFn({ facing: "front", dy: 0, eye: "happy", mouth: "happy", arms: "up", sparkle: true }),
      drawFn({ facing: "front", dy: -2, eye: "happy", mouth: "happy", arms: "up", sparkle: true, showShadow: false }),
      drawFn({ facing: "front", dy: 0, eye: "happy", mouth: "happy" }),
      drawFn({ facing: "front", dy: 0 }),
    ],
    drag: [
      drawFn({ facing: "front", dy: -1, eye: "wide", mouth: "surprised", arms: "up", legs: "flailA", showShadow: false }),
      drawFn({ facing: "front", dy: -1, eye: "wide", mouth: "surprised", arms: "up", legs: "flailB", showShadow: false }),
      drawFn({ facing: "front", dy: -1, eye: "wide", mouth: "surprised", arms: "up", legs: "flailA", showShadow: false }),
      drawFn({ facing: "front", dy: -1, eye: "wide", mouth: "surprised", arms: "up", legs: "flailB", showShadow: false }),
    ],
    fall: [
      drawFn({ facing: "front", dy: -1, eye: "wide", mouth: "surprised", arms: "up", legs: "flailA", showShadow: false }),
      drawFn({ facing: "front", dy: -1, eye: "wide", mouth: "surprised", arms: "up", legs: "flailB", showShadow: false }),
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
  { id: "whale", pal: WHALE_PAL, anims: buildStandardAnimations(drawWhale) },
  { id: "octopus", pal: OCTOPUS_PAL, anims: buildStandardAnimations(drawOctopus) },
  { id: "shark", pal: SHARK_PAL, anims: buildStandardAnimations(drawShark) },
  { id: "jellyfish", pal: JELLY_PAL, anims: buildStandardAnimations(drawJellyfish) },
  { id: "crab", pal: CRAB_PAL, anims: buildStandardAnimations(drawCrab) },
  { id: "seal", pal: SEAL_PAL, anims: buildStandardAnimations(drawSeal) },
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
    reports.push(validateStrip(`ocean/${ch.id}/${animName}`, strip, ch.pal, { expectGrounded: grounded }));
  }

  const zzzStrip = packHorizontalStrip(ch.anims.zzz);
  writePng(path.join(dir, "sleep", "zzz-overlay.png"), zzzStrip.width, zzzStrip.height, zzzStrip.data);
  reports.push(validateStrip(`ocean/${ch.id}/zzz`, zzzStrip, ch.pal, { expectGrounded: false }));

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
  console.error("Ocean Pack sprite validation FAILED:");
  for (const f of failures) console.error(f.name, f.errors.slice(0, 5));
  process.exit(1);
}

console.log("=== Ocean Pack (Whale, Octopus, Shark, Jellyfish, Crab, Seal) Validation PASSED ===");
for (const r of reports.filter((x) => x.name.endsWith("/idle") || x.name.endsWith("/walk"))) {
  console.log(`${r.name.padEnd(28)} | frames=${r.frameCount} | bounds=(${r.bounds.minX},${r.bounds.minY},${r.bounds.width}x${r.bounds.height})`);
}
if (PREVIEW_OUT) {
  savePreview(PREVIEW_OUT, previewRows);
  console.log(`Saved Ocean Pack preview: ${PREVIEW_OUT}`);
}
