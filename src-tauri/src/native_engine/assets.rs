use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Cursor;

pub const SPRITE_FRAME_SIZE: usize = 64;
pub const SPRITE_BOTTOM_MARGIN_PX: f64 = 2.0; // Rows 62..63 empty -> row 61 sits 0 px flush on taskbar
pub const STAGE_WIDTH: i32 = 364;
pub const STAGE_HEIGHT: i32 = 164;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CharacterId {
    Bear,
    OrangeCat,
    Caterpillar,
    Turtle,
    Snail,
    Hedgehog,
}

pub const CHARACTER_ORDER: [CharacterId; 6] = [
    CharacterId::Bear,
    CharacterId::OrangeCat,
    CharacterId::Caterpillar,
    CharacterId::Turtle,
    CharacterId::Snail,
    CharacterId::Hedgehog,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PetSize {
    Small,
    Medium,
    Large,
}

impl PetSize {
    pub const ALL: [PetSize; 3] = [PetSize::Small, PetSize::Medium, PetSize::Large];

    /// Exact half-integer render scales matching our 2x-upscaled 32x32 art grid (3 / 4 / 5 px per art-px).
    pub fn scale(self) -> f64 {
        match self {
            PetSize::Small => 1.5,
            PetSize::Medium => 2.0,
            PetSize::Large => 2.5,
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            PetSize::Small => "S",
            PetSize::Medium => "M",
            PetSize::Large => "L",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnimationName {
    Idle,
    Walk,
    Sit,
    Sleep,
    Jump,
    Happy,
    Drag,
    Fall,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
}

/// Decoded RGBA8 image buffer.
#[derive(Clone)]
pub struct RgbaImage {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u8>,
}

/// One animation clip stored as tightly packed `64x64` RGBA frames.
pub struct SpriteClip {
    pub frames: Vec<RgbaImage>,
    pub overlay_frames: Option<Vec<RgbaImage>>,
    pub fps: f64,
    pub overlay_fps: f64,
    pub loop_clip: bool,
    pub loop_start_frame: usize,
}

pub struct CharacterSprites {
    clips: [SpriteClip; 8],
}

impl CharacterSprites {
    pub fn clip(&self, anim: AnimationName) -> &SpriteClip {
        &self.clips[anim as usize]
    }
}

struct ClipSpec {
    bytes: &'static [u8],
    frame_count: usize,
    fps: f64,
    loop_clip: bool,
    loop_start_frame: usize,
    overlay_bytes: Option<&'static [u8]>,
    overlay_frames: usize,
    overlay_fps: f64,
}

/// Manages embedded PNG assets with lazy per-character decoding so RAM stays ultra-low.
pub struct AssetBank {
    masters: [RgbaImage; 6],
    loaded: HashMap<CharacterId, CharacterSprites>,
}

impl AssetBank {
    pub fn new() -> Self {
        let masters = [
            decode_png(include_bytes!(
                "../../../src/assets/bears/master/little-bear-master.png"
            )),
            decode_png(include_bytes!(
                "../../../src/assets/cats/master/orange-cat-master.png"
            )),
            decode_png(include_bytes!(
                "../../../src/assets/caterpillars/master/caterpillar-master.png"
            )),
            decode_png(include_bytes!(
                "../../../src/assets/turtles/master/turtle-master.png"
            )),
            decode_png(include_bytes!(
                "../../../src/assets/snails/master/snail-master.png"
            )),
            decode_png(include_bytes!(
                "../../../src/assets/hedgehogs/master/hedgehog-master.png"
            )),
        ];

        Self {
            masters,
            loaded: HashMap::new(),
        }
    }

    pub fn master_icon(&self, id: CharacterId) -> &RgbaImage {
        &self.masters[id as usize]
    }

    pub fn sprites(&mut self, id: CharacterId) -> &CharacterSprites {
        self.loaded.entry(id).or_insert_with(|| load_character(id))
    }

    /// Releases decoded sprite sheets for characters not currently displayed by any pet slot.
    pub fn retain_only(&mut self, active: &[CharacterId]) {
        self.loaded.retain(|id, _| active.contains(id));
    }
}

fn decode_png(bytes: &[u8]) -> RgbaImage {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().expect("embedded PNG header invalid");
    let buf_size = reader
        .output_buffer_size()
        .expect("embedded PNG buffer size unknown");
    let mut raw = vec![0u8; buf_size];
    let info = reader.next_frame(&mut raw).expect("embedded PNG frame decode failed");
    let w = info.width as usize;
    let h = info.height as usize;
    let slice = &raw[..info.buffer_size()];

    let data = match info.color_type {
        png::ColorType::Rgba => slice.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity(w * h * 4);
            for chunk in slice.chunks_exact(3) {
                out.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity(w * h * 4);
            for chunk in slice.chunks_exact(2) {
                out.extend_from_slice(&[chunk[0], chunk[0], chunk[0], chunk[1]]);
            }
            out
        }
        png::ColorType::Grayscale => {
            let mut out = Vec::with_capacity(w * h * 4);
            for &g in slice {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        png::ColorType::Indexed => unreachable!("EXPAND transforms indexed PNGs"),
    };

    RgbaImage {
        width: w,
        height: h,
        data,
    }
}

fn slice_horizontal_strip(bytes: &[u8], frame_count: usize) -> Vec<RgbaImage> {
    let strip = decode_png(bytes);
    let fw = SPRITE_FRAME_SIZE;
    let fh = SPRITE_FRAME_SIZE;
    let mut frames = Vec::with_capacity(frame_count);

    for idx in 0..frame_count {
        let mut frame_data = vec![0u8; fw * fh * 4];
        let src_x0 = idx * fw;
        for y in 0..fh.min(strip.height) {
            let src_row = (y * strip.width + src_x0) * 4;
            let dst_row = y * fw * 4;
            let copy_len = fw.min(strip.width.saturating_sub(src_x0)) * 4;
            frame_data[dst_row..dst_row + copy_len]
                .copy_from_slice(&strip.data[src_row..src_row + copy_len]);
        }
        frames.push(RgbaImage {
            width: fw,
            height: fh,
            data: frame_data,
        });
    }
    frames
}

fn decode_clip(spec: ClipSpec) -> SpriteClip {
    let frames = slice_horizontal_strip(spec.bytes, spec.frame_count);
    let overlay_frames = spec
        .overlay_bytes
        .map(|b| slice_horizontal_strip(b, spec.overlay_frames));
    SpriteClip {
        frames,
        overlay_frames,
        fps: spec.fps,
        overlay_fps: spec.overlay_fps,
        loop_clip: spec.loop_clip,
        loop_start_frame: spec.loop_start_frame,
    }
}

fn load_character(id: CharacterId) -> CharacterSprites {
    let specs = match id {
        CharacterId::Bear => [
            ClipSpec { bytes: include_bytes!("../../../src/assets/bears/idle/idle-sheet.png"), frame_count: 6, fps: 4.0, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/bears/walk/walk-sheet.png"), frame_count: 6, fps: 8.0, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/bears/sit/sit-sheet.png"), frame_count: 6, fps: 4.5, loop_clip: true, loop_start_frame: 2, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/bears/sleep/sleep-sheet.png"), frame_count: 6, fps: 3.5, loop_clip: true, loop_start_frame: 0, overlay_bytes: Some(include_bytes!("../../../src/assets/bears/sleep/zzz-overlay.png")), overlay_frames: 3, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/bears/jump/jump-sheet.png"), frame_count: 6, fps: 10.0, loop_clip: false, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/bears/happy/happy-sheet.png"), frame_count: 6, fps: 7.0, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/bears/drag/drag-sheet.png"), frame_count: 4, fps: 7.0, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/bears/fall/fall-sheet.png"), frame_count: 2, fps: 10.0, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
        ],
        CharacterId::OrangeCat => [
            ClipSpec { bytes: include_bytes!("../../../src/assets/cats/idle/idle-sheet.png"), frame_count: 6, fps: 4.5, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/cats/walk/walk-sheet.png"), frame_count: 6, fps: 8.5, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/cats/sit/sit-sheet.png"), frame_count: 6, fps: 4.5, loop_clip: true, loop_start_frame: 2, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/cats/sleep/sleep-sheet.png"), frame_count: 6, fps: 3.5, loop_clip: true, loop_start_frame: 0, overlay_bytes: Some(include_bytes!("../../../src/assets/cats/sleep/zzz-overlay.png")), overlay_frames: 3, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/cats/jump/jump-sheet.png"), frame_count: 6, fps: 10.0, loop_clip: false, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/cats/happy/happy-sheet.png"), frame_count: 6, fps: 7.5, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/cats/drag/drag-sheet.png"), frame_count: 4, fps: 7.0, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/cats/fall/fall-sheet.png"), frame_count: 2, fps: 10.0, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
        ],
        CharacterId::Caterpillar => [
            ClipSpec { bytes: include_bytes!("../../../src/assets/caterpillars/idle/idle-sheet.png"), frame_count: 6, fps: 4.5, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/caterpillars/walk/walk-sheet.png"), frame_count: 6, fps: 8.0, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/caterpillars/sit/sit-sheet.png"), frame_count: 6, fps: 4.5, loop_clip: true, loop_start_frame: 2, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/caterpillars/sleep/sleep-sheet.png"), frame_count: 6, fps: 3.5, loop_clip: true, loop_start_frame: 0, overlay_bytes: Some(include_bytes!("../../../src/assets/caterpillars/sleep/zzz-overlay.png")), overlay_frames: 3, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/caterpillars/jump/jump-sheet.png"), frame_count: 6, fps: 10.0, loop_clip: false, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/caterpillars/happy/happy-sheet.png"), frame_count: 6, fps: 7.5, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/caterpillars/drag/drag-sheet.png"), frame_count: 4, fps: 7.5, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/caterpillars/fall/fall-sheet.png"), frame_count: 2, fps: 10.0, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
        ],
        CharacterId::Turtle => [
            ClipSpec { bytes: include_bytes!("../../../src/assets/turtles/idle/idle-sheet.png"), frame_count: 6, fps: 4.0, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/turtles/walk/walk-sheet.png"), frame_count: 6, fps: 7.0, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/turtles/sit/sit-sheet.png"), frame_count: 6, fps: 4.0, loop_clip: true, loop_start_frame: 2, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/turtles/sleep/sleep-sheet.png"), frame_count: 6, fps: 3.5, loop_clip: true, loop_start_frame: 0, overlay_bytes: Some(include_bytes!("../../../src/assets/turtles/sleep/zzz-overlay.png")), overlay_frames: 3, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/turtles/jump/jump-sheet.png"), frame_count: 6, fps: 10.0, loop_clip: false, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/turtles/happy/happy-sheet.png"), frame_count: 6, fps: 7.0, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/turtles/drag/drag-sheet.png"), frame_count: 4, fps: 7.5, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/turtles/fall/fall-sheet.png"), frame_count: 2, fps: 10.0, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
        ],
        CharacterId::Snail => [
            ClipSpec { bytes: include_bytes!("../../../src/assets/snails/idle/idle-sheet.png"), frame_count: 6, fps: 4.0, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/snails/walk/walk-sheet.png"), frame_count: 6, fps: 7.0, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/snails/sit/sit-sheet.png"), frame_count: 6, fps: 4.0, loop_clip: true, loop_start_frame: 2, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/snails/sleep/sleep-sheet.png"), frame_count: 6, fps: 3.5, loop_clip: true, loop_start_frame: 0, overlay_bytes: Some(include_bytes!("../../../src/assets/snails/sleep/zzz-overlay.png")), overlay_frames: 3, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/snails/jump/jump-sheet.png"), frame_count: 6, fps: 10.0, loop_clip: false, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/snails/happy/happy-sheet.png"), frame_count: 6, fps: 7.0, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/snails/drag/drag-sheet.png"), frame_count: 4, fps: 7.0, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/snails/fall/fall-sheet.png"), frame_count: 2, fps: 10.0, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
        ],
        CharacterId::Hedgehog => [
            ClipSpec { bytes: include_bytes!("../../../src/assets/hedgehogs/idle/idle-sheet.png"), frame_count: 6, fps: 4.5, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/hedgehogs/walk/walk-sheet.png"), frame_count: 6, fps: 8.5, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/hedgehogs/sit/sit-sheet.png"), frame_count: 6, fps: 4.5, loop_clip: true, loop_start_frame: 2, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/hedgehogs/sleep/sleep-sheet.png"), frame_count: 6, fps: 3.5, loop_clip: true, loop_start_frame: 0, overlay_bytes: Some(include_bytes!("../../../src/assets/hedgehogs/sleep/zzz-overlay.png")), overlay_frames: 3, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/hedgehogs/jump/jump-sheet.png"), frame_count: 6, fps: 10.0, loop_clip: false, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/hedgehogs/happy/happy-sheet.png"), frame_count: 6, fps: 7.5, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/hedgehogs/drag/drag-sheet.png"), frame_count: 4, fps: 7.5, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!("../../../src/assets/hedgehogs/fall/fall-sheet.png"), frame_count: 2, fps: 10.0, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
        ],
    };

    CharacterSprites {
        clips: specs.map(decode_clip),
    }
}
