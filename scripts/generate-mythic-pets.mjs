import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const PROJECT_ROOT = path.resolve(__dirname, "..");
const ASSETS_BASE = path.join(PROJECT_ROOT, "src", "assets", "mythic");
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

const KITSUNE_PAL = {
  ...SHARED,
  FUR: "#FFF8EE",     // Snowy spirit-fox fur
  FUR_DK: "#DFD2C3",  // Warm pearl shade
  RED: "#E04438",     // Iconic vermilion shrine-fox markings & ear/tail tips
  RED_DK: "#A82A24",  // Deep vermilion shade
  GOLD: "#F5C242",    // Shrine bell gold
};

const PHOENIX_PAL = {
  ...SHARED,
  RED: "#E84530",     // Fiery crimson plumage
  RED_DK: "#AD261F",  // Deep crimson shade
  OR: "#F7872E",      // Sunset flame orange
  GOLD: "#FFE054",    // Radiant golden crest & tail plumes
  BEAK: "#F5B82E",    // Sharp golden beak
};

const UNICORN_PAL = {
  ...SHARED,
  BODY: "#FFF9F5",    // Pearl white coat
  BODY_DK: "#DED6E6", // Soft lavender-pearl shade
  HORN: "#F7C948",    // Gleaming golden spiral horn
  HORN_HI: "#FFF09E", // Horn shine
  MANE_P: "#F78CB6",  // Pastel pink mane
  MANE_B: "#8CCCF7",  // Pastel sky mane stripe
  MANE_L: "#C69CF5",  // Pastel lavender mane stripe
  HOOF: "#8F6B94",    // Cozy plum hooves
};

const YETI_PAL = {
  ...SHARED,
  FUR: "#F2FAFF",     // Shaggy snow-white fur
  FUR_HI: "#FFFFFF",  // Snow highlight
  FUR_DK: "#BDD8EB",  // Icy shadow blue-white
  SKIN: "#75B9E0",    // Frosty blue Yeti face & hands
  SKIN_DK: "#4B8AB3", // Frosty shade
  HORN: "#A8D5F0",    // Curved pale ice horns
};

const KRAKEN_PAL = {
  ...SHARED,
  BODY: "#C73C5C",    // Deep berry-crimson sea titan
  BODY_HI: "#EB6A84", // Highlight
  BODY_DK: "#8C223D", // Deep shade
  SUCKER: "#F7C1B8",  // Soft coral tentacle underside
  EYE: "#FFE054",     // Glowing golden titan eyes
};

const PEGASUS_PAL = {
  ...SHARED,
  BODY: "#FFF7EB",    // Warm cloud-cream coat
  BODY_DK: "#DFD3C3", // Soft warm shadow
  WING: "#FFFFFF",    // Pure feathered angel wings
  WING_DK: "#C5DCF2", // Sky feather shadow
  MANE: "#63B8F2",    // Flowing sky-blue mane & tail
  MANE_DK: "#3B86C4", // Deep sky mane
  HOOF: "#D4A359",    // Warm golden hooves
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
// 1. KITSUNE — Snowy spirit fox with red markings, golden bell & multi-tails!
// ============================================================================
function drawKitsune(opts = {}) {
  const {
    facing = "front", dy = 0, sit = false, sleep = false,
    eye = "open", mouth = "normal", legs = "stand",
    sparkle = false, showShadow = true,
  } = opts;
  const g = new ArtGrid();
  const P = KITSUNE_PAL;

  if (sleep) {
    const by = 21 + dy;
    const sh = 30 - by;
    // Fan of fluffy red-tipped spirit tails curled behind
    g.roundedRect(4, by - 1, 6, 6, P.FUR); g.rect(4, by - 1, 3, 2, P.RED);
    g.roundedRect(7, by - 2, 6, 5, P.FUR); g.rect(8, by - 2, 3, 2, P.RED);
    g.roundedRect(9, by, 15, sh, P.FUR);
    g.rect(10, by + sh - 2, 13, 2, P.FUR_DK);
    g.rect(16, by - 3, 3, 3, P.FUR); g.rect(16, by - 3, 2, 1, P.RED);
    g.rect(20, by - 3, 3, 3, P.FUR); g.rect(21, by - 3, 2, 1, P.RED);
    g.rect(18, by + 4, 2, 1, P.INK);
    g.px(21, by + 5, P.RED);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 9);
    return g;
  }

  if (facing === "side") {
    const by = 14 + dy;
    // Iconic 3-plume fanned spirit fox tails with red tips!
    g.roundedRect(4, by + 2, 5, 6, P.FUR); g.rect(4, by + 1, 3, 2, P.RED);
    g.roundedRect(6, by + 6, 6, 6, P.FUR); g.rect(5, by + 6, 2, 3, P.RED);
    g.roundedRect(8, by + 1, 4, 5, P.FUR); g.rect(8, by, 2, 2, P.RED);
    // White fox body + red scarf & gold shrine bell
    g.roundedRect(10, by + 7, 11, 7, P.FUR);
    g.rect(11, by + 12, 9, 2, P.FUR_DK);
    g.rect(16, by + 7, 5, 2, P.RED);
    g.rect(19, by + 8, 2, 2, P.GOLD);
    // Head + pointed snout + tall red-tipped ears
    g.roundedRect(14, by, 10, 8, P.FUR);
    g.rect(22, by + 4, 3, 3, P.FUR);
    g.px(24, by + 4, P.INK);
    g.rect(14, by - 4, 3, 5, P.FUR); g.rect(14, by - 4, 2, 2, P.RED);
    g.rect(19, by - 3, 2, 4, P.FUR_DK); g.px(19, by - 3, P.RED);
    // Expressive eye + red eye-corner mark
    g.rect(19, by + 2, 2, 2, P.INK); g.px(19, by + 2, P.WHITE);
    g.px(18, by + 3, P.RED);
    // Paws
    if (legs === "walkA") {
      g.rect(11, by + 13, 3, 3, P.RED_DK);
      g.rect(18, by + 13, 3, 3, P.RED);
    } else if (legs === "walkB") {
      g.rect(13, by + 13, 3, 3, P.RED);
      g.rect(16, by + 13, 3, 3, P.RED_DK);
    } else {
      g.rect(11, by + 13, 3, 3, P.RED);
      g.rect(18, by + 13, 3, 3, P.RED);
    }
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 7);
    return g;
  }

  const by = (sit ? 15 : 14) + dy;
  const fy = dy < 0 ? 27 + dy : 27;

  // 1. Multi-tail spirit fan peeking out left & right!
  g.roundedRect(5, by + 4, 5, 7, P.FUR);  g.rect(5, by + 3, 3, 2, P.RED);
  g.roundedRect(22, by + 4, 5, 7, P.FUR); g.rect(24, by + 3, 3, 2, P.RED);

  // 2. Tall red-tipped fox ears!
  g.rect(9, by - 4, 3, 5, P.FUR);  g.rect(9, by - 4, 2, 2, P.RED);
  g.rect(20, by - 4, 3, 5, P.FUR); g.rect(21, by - 4, 2, 2, P.RED);

  // 3. Cute head + forehead shrine mark + body + red collar & golden bell
  g.roundedRect(9, by, 14, 9, P.FUR);
  g.px(15, by + 1, P.RED); g.px(16, by + 1, P.RED);
  g.px(15, by + 2, P.RED); g.px(16, by + 2, P.RED);
  const bodyH = Math.min(7, 29 - (by + 8));
  g.roundedRect(10, by + 8, 12, bodyH, P.FUR);
  g.rect(11, by + 8 + bodyH - 2, 10, 2, P.FUR_DK);
  g.rect(11, by + 8, 10, 2, P.RED);
  g.rect(15, by + 9, 2, 2, P.GOLD);

  // 4. Shiny eyes + vermilion cheek-whisker accents + cute mouth
  drawShinyEyes(g, 11, 19, by + 3, eye);
  g.px(10, by + 4, P.RED); g.px(21, by + 4, P.RED);
  if (mouth === "happy") {
    g.rect(14, by + 6, 4, 2, P.RED);
    g.rect(14, by + 6, 4, 1, P.INK);
  } else if (mouth === "surprised") {
    g.rect(15, by + 6, 2, 2, P.INK);
  } else {
    g.px(14, by + 5, P.INK); g.px(15, by + 6, P.INK); g.px(16, by + 6, P.INK); g.px(17, by + 5, P.INK);
  }

  // 5. Little red-socked fox paws
  if (sit) {
    g.rect(10, 28, 4, 2, P.RED_DK);
    g.rect(18, 28, 4, 2, P.RED_DK);
  } else if (legs === "flailA" || legs === "flailB") {
    const f = legs === "flailA" ? 0 : 1;
    g.rect(11, fy + f, 3, 2, P.RED);
    g.rect(18, fy + 1 - f, 3, 2, P.RED);
  } else {
    g.rect(11, fy, 3, 3, P.RED);
    g.rect(18, fy, 3, 3, P.RED);
  }

  g.outline(P.OUTLINE);
  if (sparkle) drawSparkles(g, by - 5);
  if (showShadow) g.shadow(16, ART_BASELINE_Y, 6);
  return g;
}

// ============================================================================
// 2. PHOENIX — Crimson & golden flame bird with fiery crown crest & tail plumes!
// ============================================================================
function drawPhoenix(opts = {}) {
  const {
    facing = "front", dy = 0, sit = false, sleep = false,
    eye = "open", legs = "stand", wings = "rest",
    sparkle = false, showShadow = true,
  } = opts;
  const g = new ArtGrid();
  const P = PHOENIX_PAL;

  if (sleep) {
    const by = 21 + dy;
    const sh = 30 - by;
    g.rect(5, by + 2, 5, 4, P.GOLD); g.rect(7, by + 1, 4, 4, P.OR);
    g.roundedRect(9, by, 15, sh, P.RED);
    g.rect(12, by + 3, 7, 4, P.OR);
    g.rect(17, by - 2, 4, 2, P.GOLD);
    g.rect(19, by + 3, 2, 1, P.INK);
    g.rect(23, by + 4, 2, 2, P.BEAK);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 9);
    return g;
  }

  if (facing === "side") {
    const by = 14 + dy;
    // Flowing fiery gold-orange tail plumes behind
    g.rect(4, by + 4, 5, 3, P.GOLD);
    g.rect(5, by + 7, 6, 3, P.OR);
    g.rect(7, by + 10, 5, 3, P.RED_DK);
    // Round fiery body + glowing breast + folded/flapping wing
    g.roundedRect(10, by + 5, 12, 9, P.RED);
    g.rect(17, by + 7, 5, 6, P.GOLD);
    g.roundedRect(11, wings === "up" ? by + 2 : by + 6, 7, 5, P.OR);
    g.rect(11, wings === "up" ? by + 2 : by + 6, 5, 2, P.GOLD);
    // Head + iconic golden flame crown crest + sharp beak
    g.roundedRect(14, by, 9, 7, P.RED);
    g.rect(15, by - 3, 2, 3, P.GOLD);
    g.rect(18, by - 4, 2, 4, P.GOLD);
    g.px(16, by - 2, P.OR);
    g.rect(23, by + 3, 3, 2, P.BEAK);
    g.rect(19, by + 2, 2, 2, P.INK); g.px(19, by + 2, P.WHITE);
    // Golden talons
    if (legs === "walkA") {
      g.rect(12, by + 13, 3, 3, P.OR);
      g.rect(17, by + 13, 3, 3, P.BEAK);
    } else if (legs === "walkB") {
      g.rect(14, by + 13, 3, 3, P.BEAK);
      g.rect(16, by + 13, 3, 3, P.OR);
    } else {
      g.rect(12, by + 13, 3, 3, P.BEAK);
      g.rect(17, by + 13, 3, 3, P.BEAK);
    }
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 7);
    return g;
  }

  const by = (sit ? 15 : 14) + dy;
  const fy = dy < 0 ? 27 + dy : 27;

  // 1. Fiery tail plumes fanning behind
  g.rect(7, by + 9, 4, 4, P.GOLD);
  g.rect(21, by + 9, 4, 4, P.GOLD);

  // 2. Iconic 3-plume golden flame crown crest!
  g.rect(12, by - 3, 2, 3, P.OR);
  g.rect(15, by - 5, 2, 5, P.GOLD);
  g.rect(18, by - 3, 2, 3, P.OR);
  g.px(13, by - 4, P.GOLD); g.px(18, by - 4, P.GOLD);

  // 3. Round fiery body + golden belly + spread wings
  g.roundedRect(10, by, 12, 8, P.RED);
  const bodyH = Math.min(7, 29 - (by + 7));
  g.roundedRect(9, by + 7, 14, bodyH, P.RED);
  g.roundedRect(12, by + 8, 8, Math.max(3, bodyH - 1), P.GOLD);
  g.rect(13, by + 9, 6, 2, P.OR);

  if (wings === "up") {
    g.roundedRect(5, by + 3, 5, 5, P.OR); g.rect(5, by + 2, 3, 2, P.GOLD);
    g.roundedRect(22, by + 3, 5, 5, P.OR); g.rect(24, by + 2, 3, 2, P.GOLD);
  } else {
    g.roundedRect(6, by + 7, 4, 6, P.OR); g.rect(6, by + 11, 3, 2, P.GOLD);
    g.roundedRect(22, by + 7, 4, 6, P.OR); g.rect(23, by + 11, 3, 2, P.GOLD);
  }

  // 4. Expressive eyes & golden beak
  drawShinyEyes(g, 11, 19, by + 3, eye);
  g.rect(15, by + 4, 2, 2, P.BEAK);
  g.px(10, by + 5, P.GOLD); g.px(21, by + 5, P.GOLD);

  // 5. Golden bird feet
  if (sit) {
    g.rect(11, 28, 3, 2, P.OR);
    g.rect(18, 28, 3, 2, P.OR);
  } else if (legs === "flailA" || legs === "flailB") {
    const f = legs === "flailA" ? 0 : 1;
    g.rect(11, fy + f, 3, 2, P.BEAK);
    g.rect(18, fy + 1 - f, 3, 2, P.BEAK);
  } else {
    g.rect(11, fy, 3, 3, P.BEAK);
    g.rect(18, fy, 3, 3, P.BEAK);
  }

  g.outline(P.OUTLINE);
  if (sparkle) drawSparkles(g, by - 5);
  if (showShadow) g.shadow(16, ART_BASELINE_Y, 6);
  return g;
}

// ============================================================================
// 3. UNICORN — Pearl-white chibi pony with golden horn & pastel rainbow mane!
// ============================================================================
function drawUnicorn(opts = {}) {
  const {
    facing = "front", dy = 0, sit = false, sleep = false,
    eye = "open", mouth = "normal", legs = "stand",
    sparkle = false, showShadow = true,
  } = opts;
  const g = new ArtGrid();
  const P = UNICORN_PAL;

  if (sleep) {
    const by = 21 + dy;
    const sh = 30 - by;
    g.rect(5, by + 2, 4, 2, P.MANE_P); g.rect(5, by + 4, 4, 2, P.MANE_B);
    g.roundedRect(8, by, 16, sh, P.BODY);
    g.rect(9, by + sh - 2, 14, 2, P.BODY_DK);
    g.rect(14, by - 1, 5, 3, P.MANE_L);
    g.rect(22, by - 2, 3, 2, P.HORN);
    g.rect(19, by + 3, 2, 1, P.INK);
    g.px(21, by + 5, P.BLUSH);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 9);
    return g;
  }

  if (facing === "side") {
    const by = 14 + dy;
    // Pastel rainbow tail!
    g.rect(5, by + 7, 5, 2, P.MANE_P);
    g.rect(5, by + 9, 5, 2, P.MANE_L);
    g.rect(6, by + 11, 4, 2, P.MANE_B);
    // Pearl pony body + pastel mane down neck!
    g.roundedRect(9, by + 7, 13, 7, P.BODY);
    g.rect(10, by + 12, 11, 2, P.BODY_DK);
    g.rect(13, by + 2, 3, 6, P.MANE_P);
    g.rect(12, by + 4, 3, 4, P.MANE_L);
    g.rect(11, by + 6, 3, 3, P.MANE_B);
    // Head + ears + GLEAMING GOLDEN UNICORN HORN!
    g.roundedRect(15, by, 10, 8, P.BODY);
    g.rect(16, by - 2, 2, 2, P.BODY);
    g.rect(21, by - 4, 2, 4, P.HORN); g.px(22, by - 5, P.HORN_HI);
    g.rect(20, by + 2, 2, 2, P.INK); g.px(20, by + 2, P.WHITE);
    g.px(23, by + 5, P.BLUSH);
    // Legs with cute hooves
    if (legs === "walkA") {
      g.rect(10, by + 13, 3, 3, P.BODY_DK); g.rect(10, by + 15, 3, 1, P.HOOF);
      g.rect(18, by + 13, 3, 3, P.BODY);    g.rect(18, by + 15, 3, 1, P.HOOF);
    } else if (legs === "walkB") {
      g.rect(12, by + 13, 3, 3, P.BODY);    g.rect(12, by + 15, 3, 1, P.HOOF);
      g.rect(16, by + 13, 3, 3, P.BODY_DK); g.rect(16, by + 15, 3, 1, P.HOOF);
    } else {
      g.rect(10, by + 13, 3, 3, P.BODY);    g.rect(10, by + 15, 3, 1, P.HOOF);
      g.rect(18, by + 13, 3, 3, P.BODY);    g.rect(18, by + 15, 3, 1, P.HOOF);
    }
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 7);
    return g;
  }

  const by = (sit ? 15 : 14) + dy;
  const fy = dy < 0 ? 27 + dy : 27;

  // 1. Pastel rainbow tail peeking right!
  g.rect(22, by + 8, 4, 2, P.MANE_P);
  g.rect(22, by + 10, 4, 2, P.MANE_B);

  // 2. Pony ears + ICONIC GOLDEN UNICORN HORN right in center!
  g.rect(9, by - 3, 3, 4, P.BODY);
  g.rect(20, by - 3, 3, 4, P.BODY);
  g.rect(15, by - 5, 2, 5, P.HORN);
  g.px(15, by - 4, P.HORN_HI); g.px(16, by - 2, P.HORN_HI);

  // 3. Cute pearl head + rainbow forelock bangs + plump body!
  g.roundedRect(9, by, 14, 9, P.BODY);
  g.rect(11, by, 4, 2, P.MANE_P);
  g.rect(15, by, 3, 2, P.MANE_L);
  g.rect(18, by, 3, 2, P.MANE_B);
  const bodyH = Math.min(7, 29 - (by + 8));
  g.roundedRect(10, by + 8, 12, bodyH, P.BODY);
  g.rect(11, by + 8 + bodyH - 2, 10, 2, P.BODY_DK);

  // 4. Shiny eyes, rosy blush, cute smile
  drawShinyEyes(g, 11, 19, by + 3, eye);
  g.px(10, by + 5, P.BLUSH); g.px(21, by + 5, P.BLUSH);
  if (mouth === "happy") {
    g.rect(14, by + 6, 4, 2, P.BLUSH);
    g.rect(14, by + 6, 4, 1, P.INK);
  } else if (mouth === "surprised") {
    g.rect(15, by + 6, 2, 2, P.INK);
  } else {
    g.rect(14, by + 6, 4, 1, P.INK);
  }

  // 5. Hooved feet
  if (sit) {
    g.rect(10, 28, 4, 2, P.HOOF);
    g.rect(18, 28, 4, 2, P.HOOF);
  } else if (legs === "flailA" || legs === "flailB") {
    const f = legs === "flailA" ? 0 : 1;
    g.rect(11, fy + f, 3, 2, P.HOOF);
    g.rect(18, fy + 1 - f, 3, 2, P.HOOF);
  } else {
    g.rect(11, fy, 3, 3, P.BODY); g.rect(11, fy + 2, 3, 1, P.HOOF);
    g.rect(18, fy, 3, 3, P.BODY); g.rect(18, fy + 2, 3, 1, P.HOOF);
  }

  g.outline(P.OUTLINE);
  if (sparkle) drawSparkles(g, by - 5);
  if (showShadow) g.shadow(16, ART_BASELINE_Y, 6);
  return g;
}

// ============================================================================
// 4. YETI — Fluffy snow-white monster buddy with icy-blue face & cute horns!
// ============================================================================
function drawYeti(opts = {}) {
  const {
    facing = "front", dy = 0, sit = false, sleep = false,
    eye = "open", mouth = "normal", legs = "stand", arms = "rest",
    sparkle = false, showShadow = true,
  } = opts;
  const g = new ArtGrid();
  const P = YETI_PAL;

  if (sleep) {
    const by = 20 + dy;
    const sh = 30 - by;
    g.roundedRect(7, by, 18, sh, P.FUR);
    g.rect(8, by + sh - 2, 16, 2, P.FUR_DK);
    g.roundedRect(17, by + 2, 6, 5, P.SKIN);
    g.rect(16, by - 2, 2, 2, P.HORN); g.rect(21, by - 2, 2, 2, P.HORN);
    g.rect(19, by + 4, 2, 1, P.INK);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 9);
    return g;
  }

  if (facing === "side") {
    const by = 13 + dy;
    // Shaggy snow-white Yeti bulk + frosty blue face inset!
    g.roundedRect(8, by, 15, 14, P.FUR);
    g.rect(9, by + 11, 13, 3, P.FUR_DK);
    g.rect(10, by + 1, 10, 2, P.FUR_HI);
    // Cute curved pale-ice horn on top
    g.rect(14, by - 3, 3, 3, P.HORN); g.px(13, by - 3, P.HORN);
    // Blue face inset facing right
    g.roundedRect(16, by + 3, 7, 6, P.SKIN);
    g.rect(20, by + 4, 2, 2, P.INK); g.px(20, by + 4, P.WHITE);
    g.px(19, by + 7, P.BLUSH);
    // Big blue paw swinging
    g.rect(14, by + 9, 4, 3, P.SKIN_DK);
    // Feet
    if (legs === "walkA") {
      g.rect(9, by + 14, 4, 3, P.SKIN_DK);
      g.rect(17, by + 14, 4, 3, P.SKIN);
    } else if (legs === "walkB") {
      g.rect(11, by + 14, 4, 3, P.SKIN);
      g.rect(15, by + 14, 4, 3, P.SKIN_DK);
    } else {
      g.rect(10, by + 14, 4, 3, P.SKIN);
      g.rect(17, by + 14, 4, 3, P.SKIN);
    }
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 8);
    return g;
  }

  const by = (sit ? 14 : 13) + dy;
  const fy = dy < 0 ? 27 + dy : 27;

  // 1. Curved ice-blue Yeti horns!
  g.rect(9, by - 3, 3, 3, P.HORN);  g.px(8, by - 3, P.HORN);
  g.rect(20, by - 3, 3, 3, P.HORN); g.px(23, by - 3, P.HORN);

  // 2. Plump shaggy snow-white body!
  const bh = Math.min(15, 29 - by);
  g.roundedRect(8, by, 16, bh, P.FUR);
  g.rect(10, by + 1, 12, 2, P.FUR_HI);
  g.rect(9, by + bh - 2, 14, 2, P.FUR_DK);
  // Shaggy fur tufts on cheeks
  g.px(7, by + 5, P.FUR); g.px(24, by + 5, P.FUR);

  // Big cute blue hands
  if (arms === "up") {
    g.rect(5, by + 5, 3, 4, P.SKIN);
    g.rect(24, by + 5, 3, 4, P.SKIN);
  } else {
    g.rect(6, by + 9, 3, 4, P.SKIN);
    g.rect(23, by + 9, 3, 4, P.SKIN);
  }

  // 3. Frosty blue face mask inset + shiny eyes + cute fang/smile!
  g.roundedRect(10, by + 3, 12, 7, P.SKIN);
  drawShinyEyes(g, 11, 19, by + 4, eye);
  g.px(11, by + 7, P.BLUSH); g.px(20, by + 7, P.BLUSH);
  if (mouth === "happy") {
    g.rect(14, by + 7, 4, 2, P.INK);
    g.px(14, by + 7, P.WHITE); g.px(17, by + 7, P.WHITE);
  } else if (mouth === "surprised") {
    g.rect(15, by + 7, 2, 2, P.INK);
  } else {
    g.rect(14, by + 7, 4, 1, P.INK);
    g.px(14, by + 8, P.WHITE); g.px(17, by + 8, P.WHITE); // Tiny cute yeti fangs!
  }

  // 4. Big blue snow feet
  if (sit) {
    g.rect(9, 28, 5, 2, P.SKIN_DK);
    g.rect(18, 28, 5, 2, P.SKIN_DK);
  } else if (legs === "flailA" || legs === "flailB") {
    const f = legs === "flailA" ? 0 : 1;
    g.rect(10, fy + f, 4, 2, P.SKIN);
    g.rect(18, fy + 1 - f, 4, 2, P.SKIN);
  } else {
    g.rect(10, fy, 4, 3, P.SKIN);
    g.rect(18, fy, 4, 3, P.SKIN);
  }

  g.outline(P.OUTLINE);
  if (sparkle) drawSparkles(g, by - 4);
  if (showShadow) g.shadow(16, ART_BASELINE_Y, 7);
  return g;
}

// ============================================================================
// 5. KRAKEN — Deep crimson chibi sea titan with dramatic fins, gold eyes & curled tentacles!
// ============================================================================
function drawKraken(opts = {}) {
  const {
    facing = "front", dy = 0, sit = false, sleep = false,
    eye = "open", mouth = "normal", legs = "stand",
    sparkle = false, showShadow = true,
  } = opts;
  const g = new ArtGrid();
  const P = KRAKEN_PAL;

  if (sleep) {
    const by = 20 + dy;
    const sh = 30 - by;
    g.roundedRect(8, by, 16, sh, P.BODY);
    g.rect(6, by + 2, 3, 3, P.BODY_DK); g.rect(23, by + 2, 3, 3, P.BODY_DK);
    g.rect(9, by + sh - 2, 14, 2, P.SUCKER);
    g.rect(12, by + 4, 2, 1, P.INK); g.rect(18, by + 4, 2, 1, P.INK);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 9);
    return g;
  }

  if (facing === "side") {
    const by = 13 + dy;
    // Dramatic squid-titan mantle dome + side fin
    g.roundedRect(9, by, 14, 12, P.BODY);
    g.rect(11, by - 2, 10, 3, P.BODY);
    g.rect(12, by - 1, 6, 2, P.BODY_HI);
    g.rect(6, by + 2, 4, 4, P.BODY_DK); // Back arrow fin!
    // Glowing golden eye
    g.rect(19, by + 5, 3, 2, P.EYE); g.px(20, by + 5, P.INK);
    // Waving tentacles underneath!
    const tShift = legs === "walkA" ? 0 : legs === "walkB" ? 1 : 0;
    g.rect(8, by + 12, 3, 4 + tShift, P.BODY);  g.px(9, by + 15, P.SUCKER);
    g.rect(13, by + 12, 3, 5 - tShift, P.BODY); g.px(14, by + 15, P.SUCKER);
    g.rect(18, by + 12, 3, 4 + tShift, P.BODY); g.px(19, by + 15, P.SUCKER);
    g.rect(22, by + 11, 3, 3, P.BODY);          g.px(24, by + 11, P.SUCKER);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 8);
    return g;
  }

  const by = (sit ? 14 : 13) + dy;
  const fy = dy < 0 ? 26 + dy : 26;

  // 1. Iconic twin arrow-shaped Kraken crown fins!
  g.rect(6, by + 1, 4, 4, P.BODY_DK);  g.px(5, by + 2, P.BODY);
  g.rect(22, by + 1, 4, 4, P.BODY_DK); g.px(26, by + 2, P.BODY);

  // 2. Bulbous berry-crimson Kraken dome head!
  g.roundedRect(10, by - 2, 12, 5, P.BODY);
  g.roundedRect(9, by + 1, 14, 11, P.BODY);
  g.rect(12, by, 8, 2, P.BODY_HI);

  // 3. Glowing golden Kraken eyes (dramatic yet cute!)
  if (eye === "open" || eye === "wide") {
    g.rect(11, by + 5, 3, 2, P.EYE); g.px(12, by + 5, P.INK);
    g.rect(18, by + 5, 3, 2, P.EYE); g.px(19, by + 5, P.INK);
  } else if (eye === "happy") {
    g.px(11, by + 6, P.EYE); g.px(12, by + 5, P.EYE); g.px(13, by + 6, P.EYE);
    g.px(18, by + 6, P.EYE); g.px(19, by + 5, P.EYE); g.px(20, by + 6, P.EYE);
  } else {
    g.rect(11, by + 6, 3, 1, P.INK);
    g.rect(18, by + 6, 3, 1, P.INK);
  }
  if (mouth === "happy") {
    g.rect(14, by + 9, 4, 2, P.SUCKER);
  } else if (mouth === "surprised") {
    g.rect(15, by + 9, 2, 2, P.INK);
  } else {
    g.rect(14, by + 9, 4, 1, P.INK);
  }

  // 4. Four bouncy curled Kraken tentacles with pale suckers!
  if (sit) {
    g.rect(7, 27, 4, 3, P.BODY);  g.px(8, 29, P.SUCKER);
    g.rect(12, 27, 3, 3, P.BODY); g.px(13, 29, P.SUCKER);
    g.rect(17, 27, 3, 3, P.BODY); g.px(18, 29, P.SUCKER);
    g.rect(21, 27, 4, 3, P.BODY); g.px(23, 29, P.SUCKER);
  } else if (legs === "flailA" || legs === "flailB") {
    const f = legs === "flailA" ? 0 : 1;
    g.rect(7, fy + f, 3, 3, P.BODY);
    g.rect(12, fy + 1 - f, 3, 3, P.BODY);
    g.rect(17, fy + f, 3, 3, P.BODY);
    g.rect(22, fy + 1 - f, 3, 3, P.BODY);
  } else {
    g.rect(7, fy, 3, 4, P.BODY);  g.px(7, fy + 2, P.SUCKER);
    g.rect(12, fy, 3, 4, P.BODY); g.px(13, fy + 3, P.SUCKER);
    g.rect(17, fy, 3, 4, P.BODY); g.px(18, fy + 3, P.SUCKER);
    g.rect(22, fy, 3, 4, P.BODY); g.px(24, fy + 2, P.SUCKER);
  }

  g.outline(P.OUTLINE);
  if (sparkle) drawSparkles(g, by - 4);
  if (showShadow) g.shadow(16, ART_BASELINE_Y, 8);
  return g;
}

// ============================================================================
// 6. PEGASUS — Warm cream winged foal with sky-blue mane & feathered wings!
// ============================================================================
function drawPegasus(opts = {}) {
  const {
    facing = "front", dy = 0, sit = false, sleep = false,
    eye = "open", mouth = "normal", legs = "stand", wings = "rest",
    sparkle = false, showShadow = true,
  } = opts;
  const g = new ArtGrid();
  const P = PEGASUS_PAL;

  if (sleep) {
    const by = 21 + dy;
    const sh = 30 - by;
    g.rect(5, by + 3, 4, 3, P.MANE);
    g.roundedRect(8, by, 16, sh, P.BODY);
    g.roundedRect(11, by + 1, 7, 4, P.WING); g.rect(12, by + 4, 5, 1, P.WING_DK);
    g.rect(17, by - 2, 3, 2, P.MANE);
    g.rect(19, by + 3, 2, 1, P.INK);
    g.px(21, by + 5, P.BLUSH);
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 9);
    return g;
  }

  if (facing === "side") {
    const by = 14 + dy;
    // Flowing sky-blue tail
    g.roundedRect(5, by + 7, 5, 5, P.MANE); g.rect(6, by + 10, 3, 2, P.MANE_DK);
    // Warm cream body + feathered angel wing!
    g.roundedRect(9, by + 7, 13, 7, P.BODY);
    g.rect(10, by + 12, 11, 2, P.BODY_DK);
    if (wings === "up") {
      g.roundedRect(8, by - 1, 8, 7, P.WING); g.rect(9, by + 4, 6, 2, P.WING_DK);
    } else {
      g.roundedRect(9, by + 3, 8, 6, P.WING); g.rect(10, by + 7, 6, 2, P.WING_DK);
    }
    // Head + sky-blue mane + ears
    g.rect(14, by + 2, 3, 5, P.MANE);
    g.roundedRect(15, by, 10, 8, P.BODY);
    g.rect(16, by - 3, 2, 3, P.BODY);
    g.rect(18, by - 1, 4, 2, P.MANE);
    g.rect(20, by + 2, 2, 2, P.INK); g.px(20, by + 2, P.WHITE);
    g.px(23, by + 5, P.BLUSH);
    // Golden hooves
    if (legs === "walkA") {
      g.rect(10, by + 13, 3, 3, P.BODY_DK); g.rect(10, by + 15, 3, 1, P.HOOF);
      g.rect(18, by + 13, 3, 3, P.BODY);    g.rect(18, by + 15, 3, 1, P.HOOF);
    } else if (legs === "walkB") {
      g.rect(12, by + 13, 3, 3, P.BODY);    g.rect(12, by + 15, 3, 1, P.HOOF);
      g.rect(16, by + 13, 3, 3, P.BODY_DK); g.rect(16, by + 15, 3, 1, P.HOOF);
    } else {
      g.rect(10, by + 13, 3, 3, P.BODY);    g.rect(10, by + 15, 3, 1, P.HOOF);
      g.rect(18, by + 13, 3, 3, P.BODY);    g.rect(18, by + 15, 3, 1, P.HOOF);
    }
    g.outline(P.OUTLINE);
    if (showShadow) g.shadow(16, ART_BASELINE_Y, 7);
    return g;
  }

  const by = (sit ? 15 : 14) + dy;
  const fy = dy < 0 ? 27 + dy : 27;

  // 1. Iconic twin white feathered angel wings spreading wide!
  if (wings === "up") {
    g.roundedRect(4, by + 1, 6, 6, P.WING);  g.rect(5, by + 5, 4, 2, P.WING_DK);
    g.roundedRect(22, by + 1, 6, 6, P.WING); g.rect(23, by + 5, 4, 2, P.WING_DK);
  } else {
    g.roundedRect(4, by + 5, 6, 6, P.WING);  g.rect(5, by + 9, 4, 2, P.WING_DK);
    g.roundedRect(22, by + 5, 6, 6, P.WING); g.rect(23, by + 9, 4, 2, P.WING_DK);
  }

  // 2. Cute pony ears + flowing sky-blue mane tuft!
  g.rect(10, by - 3, 3, 4, P.BODY);
  g.rect(19, by - 3, 3, 4, P.BODY);
  g.rect(13, by - 2, 6, 3, P.MANE); g.rect(14, by - 3, 4, 2, P.MANE);

  // 3. Head + plump cream pony body
  g.roundedRect(9, by, 14, 9, P.BODY);
  g.rect(13, by, 6, 2, P.MANE);
  const bodyH = Math.min(7, 29 - (by + 8));
  g.roundedRect(10, by + 8, 12, bodyH, P.BODY);
  g.rect(11, by + 8 + bodyH - 2, 10, 2, P.BODY_DK);

  // 4. Shiny eyes & gentle smile
  drawShinyEyes(g, 11, 19, by + 3, eye);
  g.px(10, by + 5, P.BLUSH); g.px(21, by + 5, P.BLUSH);
  if (mouth === "happy") {
    g.rect(14, by + 6, 4, 2, P.BLUSH);
    g.rect(14, by + 6, 4, 1, P.INK);
  } else if (mouth === "surprised") {
    g.rect(15, by + 6, 2, 2, P.INK);
  } else {
    g.rect(14, by + 6, 4, 1, P.INK);
  }

  // 5. Golden hooves
  if (sit) {
    g.rect(10, 28, 4, 2, P.HOOF);
    g.rect(18, 28, 4, 2, P.HOOF);
  } else if (legs === "flailA" || legs === "flailB") {
    const f = legs === "flailA" ? 0 : 1;
    g.rect(11, fy + f, 3, 2, P.HOOF);
    g.rect(18, fy + 1 - f, 3, 2, P.HOOF);
  } else {
    g.rect(11, fy, 3, 3, P.BODY); g.rect(11, fy + 2, 3, 1, P.HOOF);
    g.rect(18, fy, 3, 3, P.BODY); g.rect(18, fy + 2, 3, 1, P.HOOF);
  }

  g.outline(P.OUTLINE);
  if (sparkle) drawSparkles(g, by - 4);
  if (showShadow) g.shadow(16, ART_BASELINE_Y, 6);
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
      drawFn({ facing: "side", dy: 0, legs: "walkA", wings: "up" }),
      drawFn({ facing: "side", dy: -1, legs: "stand", wings: "rest" }),
      drawFn({ facing: "side", dy: 0, legs: "walkB", wings: "rest" }),
      drawFn({ facing: "side", dy: 0, legs: "walkB", wings: "up" }),
      drawFn({ facing: "side", dy: -1, legs: "stand", wings: "rest" }),
      drawFn({ facing: "side", dy: 0, legs: "walkA", wings: "rest" }),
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
      drawFn({ facing: "front", dy: -2, arms: "up", wings: "up", showShadow: false }),
      drawFn({ facing: "front", dy: -3, eye: "happy", mouth: "happy", arms: "up", wings: "up", showShadow: false }),
      drawFn({ facing: "front", dy: -2, arms: "up", wings: "up", showShadow: false }),
      drawFn({ facing: "front", dy: 1, eye: "happy" }),
      drawFn({ facing: "front", dy: 0 }),
    ],
    happy: [
      drawFn({ facing: "front", dy: 0, eye: "happy", mouth: "happy", arms: "up", wings: "up" }),
      drawFn({ facing: "front", dy: -2, eye: "happy", mouth: "happy", arms: "up", wings: "up", sparkle: true, showShadow: false }),
      drawFn({ facing: "front", dy: 0, eye: "happy", mouth: "happy", arms: "up", wings: "rest", sparkle: true }),
      drawFn({ facing: "front", dy: -2, eye: "happy", mouth: "happy", arms: "up", wings: "up", sparkle: true, showShadow: false }),
      drawFn({ facing: "front", dy: 0, eye: "happy", mouth: "happy", wings: "rest" }),
      drawFn({ facing: "front", dy: 0 }),
    ],
    drag: [
      drawFn({ facing: "front", dy: -1, eye: "wide", mouth: "surprised", arms: "up", wings: "up", legs: "flailA", showShadow: false }),
      drawFn({ facing: "front", dy: -1, eye: "wide", mouth: "surprised", arms: "up", wings: "rest", legs: "flailB", showShadow: false }),
      drawFn({ facing: "front", dy: -1, eye: "wide", mouth: "surprised", arms: "up", wings: "up", legs: "flailA", showShadow: false }),
      drawFn({ facing: "front", dy: -1, eye: "wide", mouth: "surprised", arms: "up", wings: "rest", legs: "flailB", showShadow: false }),
    ],
    fall: [
      drawFn({ facing: "front", dy: -1, eye: "wide", mouth: "surprised", arms: "up", wings: "up", legs: "flailA", showShadow: false }),
      drawFn({ facing: "front", dy: -1, eye: "wide", mouth: "surprised", arms: "up", wings: "up", legs: "flailB", showShadow: false }),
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
  { id: "kitsune", pal: KITSUNE_PAL, anims: buildStandardAnimations(drawKitsune) },
  { id: "phoenix", pal: PHOENIX_PAL, anims: buildStandardAnimations(drawPhoenix) },
  { id: "unicorn", pal: UNICORN_PAL, anims: buildStandardAnimations(drawUnicorn) },
  { id: "yeti", pal: YETI_PAL, anims: buildStandardAnimations(drawYeti) },
  { id: "kraken", pal: KRAKEN_PAL, anims: buildStandardAnimations(drawKraken) },
  { id: "pegasus", pal: PEGASUS_PAL, anims: buildStandardAnimations(drawPegasus) },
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
    reports.push(validateStrip(`mythic/${ch.id}/${animName}`, strip, ch.pal, { expectGrounded: grounded }));
  }

  const zzzStrip = packHorizontalStrip(ch.anims.zzz);
  writePng(path.join(dir, "sleep", "zzz-overlay.png"), zzzStrip.width, zzzStrip.height, zzzStrip.data);
  reports.push(validateStrip(`mythic/${ch.id}/zzz`, zzzStrip, ch.pal, { expectGrounded: false }));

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
  console.error("Mythic Pack sprite validation FAILED:");
  for (const f of failures) console.error(f.name, f.errors.slice(0, 5));
  process.exit(1);
}

console.log("=== Mythic Pack (Kitsune, Phoenix, Unicorn, Yeti, Kraken, Pegasus) Validation PASSED ===");
for (const r of reports.filter((x) => x.name.endsWith("/idle") || x.name.endsWith("/walk"))) {
  console.log(`${r.name.padEnd(28)} | frames=${r.frameCount} | bounds=(${r.bounds.minX},${r.bounds.minY},${r.bounds.width}x${r.bounds.height})`);
}
if (PREVIEW_OUT) {
  savePreview(PREVIEW_OUT, previewRows);
  console.log(`Saved Mythic Pack preview: ${PREVIEW_OUT}`);
}
