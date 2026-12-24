use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Cursor;

pub const SPRITE_FRAME_SIZE: usize = 64;
pub const SPRITE_BOTTOM_MARGIN_PX: f64 = 2.0; // Rows 62..63 empty -> row 61 sits 0 px flush on taskbar
pub const STAGE_WIDTH: i32 = 364;
pub const STAGE_HEIGHT: i32 = 164;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PetPack {
    Animals,
    Food,
    Fantasy,
    Cozy,
    Mythic,
    Ocean,
    Element,
    Space,
}

impl PetPack {
    pub fn label(self) -> &'static str {
        match self {
            PetPack::Animals => "ANIMAL",
            PetPack::Food => "FOOD",
            PetPack::Fantasy => "FANTASY",
            PetPack::Cozy => "COZY",
            PetPack::Mythic => "MYTHIC",
            PetPack::Ocean => "OCEAN",
            PetPack::Element => "ELEMENT",
            PetPack::Space => "SPACE",
        }
    }

    pub fn prev(self) -> Self {
        match self {
            PetPack::Animals => PetPack::Space,
            PetPack::Food => PetPack::Animals,
            PetPack::Fantasy => PetPack::Food,
            PetPack::Cozy => PetPack::Fantasy,
            PetPack::Mythic => PetPack::Cozy,
            PetPack::Ocean => PetPack::Mythic,
            PetPack::Element => PetPack::Ocean,
            PetPack::Space => PetPack::Element,
        }
    }

    pub fn next(self) -> Self {
        match self {
            PetPack::Animals => PetPack::Food,
            PetPack::Food => PetPack::Fantasy,
            PetPack::Fantasy => PetPack::Cozy,
            PetPack::Cozy => PetPack::Mythic,
            PetPack::Mythic => PetPack::Ocean,
            PetPack::Ocean => PetPack::Element,
            PetPack::Element => PetPack::Space,
            PetPack::Space => PetPack::Animals,
        }
    }

    pub fn characters(self) -> &'static [CharacterId; 6] {
        match self {
            PetPack::Animals => &ANIMAL_CHARACTERS,
            PetPack::Food => &FOOD_CHARACTERS,
            PetPack::Fantasy => &FANTASY_CHARACTERS,
            PetPack::Cozy => &COZY_CHARACTERS,
            PetPack::Mythic => &MYTHIC_CHARACTERS,
            PetPack::Ocean => &OCEAN_CHARACTERS,
            PetPack::Element => &ELEMENT_CHARACTERS,
            PetPack::Space => &SPACE_CHARACTERS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CharacterId {
    // Pack 1: Animals
    Bear,
    OrangeCat,
    Caterpillar,
    Turtle,
    Snail,
    Hedgehog,
    // Pack 2: Food
    Bread,
    Milk,
    #[serde(alias = "ginger", alias = "meat")]
    Egg,
    Veggie,
    Potato,
    Fruit,
    // Pack 3: Fantasy
    Slime,
    Dino,
    Ghost,
    Mushroom,
    Dragon,
    Robot,
    // Pack 4: Cozy
    Capybara,
    Frog,
    Duck,
    Shiba,
    Axolotl,
    Penguin,
    // Pack 5: Mythic
    Kitsune,
    Phoenix,
    Unicorn,
    Yeti,
    Kraken,
    Pegasus,
    // Pack 6: Ocean
    Whale,
    Octopus,
    Shark,
    Jellyfish,
    Crab,
    Seal,
    // Pack 7: Element
    Ember,
    Droplet,
    Sprout,
    Spark,
    Frost,
    Nimbus,
    // Pack 8: Space
    Astronaut,
    Alien,
    Ufo,
    Star,
    Saturn,
    Moon,
}

impl CharacterId {
    pub fn pack(self) -> PetPack {
        match self {
            CharacterId::Bear
            | CharacterId::OrangeCat
            | CharacterId::Caterpillar
            | CharacterId::Turtle
            | CharacterId::Snail
            | CharacterId::Hedgehog => PetPack::Animals,
            CharacterId::Bread
            | CharacterId::Milk
            | CharacterId::Egg
            | CharacterId::Veggie
            | CharacterId::Potato
            | CharacterId::Fruit => PetPack::Food,
            CharacterId::Slime
            | CharacterId::Dino
            | CharacterId::Ghost
            | CharacterId::Mushroom
            | CharacterId::Dragon
            | CharacterId::Robot => PetPack::Fantasy,
            CharacterId::Capybara
            | CharacterId::Frog
            | CharacterId::Duck
            | CharacterId::Shiba
            | CharacterId::Axolotl
            | CharacterId::Penguin => PetPack::Cozy,
            CharacterId::Kitsune
            | CharacterId::Phoenix
            | CharacterId::Unicorn
            | CharacterId::Yeti
            | CharacterId::Kraken
            | CharacterId::Pegasus => PetPack::Mythic,
            CharacterId::Whale
            | CharacterId::Octopus
            | CharacterId::Shark
            | CharacterId::Jellyfish
            | CharacterId::Crab
            | CharacterId::Seal => PetPack::Ocean,
            CharacterId::Ember
            | CharacterId::Droplet
            | CharacterId::Sprout
            | CharacterId::Spark
            | CharacterId::Frost
            | CharacterId::Nimbus => PetPack::Element,
            CharacterId::Astronaut
            | CharacterId::Alien
            | CharacterId::Ufo
            | CharacterId::Star
            | CharacterId::Saturn
            | CharacterId::Moon => PetPack::Space,
        }
    }
}

pub const ANIMAL_CHARACTERS: [CharacterId; 6] = [
    CharacterId::Bear,
    CharacterId::OrangeCat,
    CharacterId::Caterpillar,
    CharacterId::Turtle,
    CharacterId::Snail,
    CharacterId::Hedgehog,
];

pub const FOOD_CHARACTERS: [CharacterId; 6] = [
    CharacterId::Bread,
    CharacterId::Milk,
    CharacterId::Egg,
    CharacterId::Veggie,
    CharacterId::Potato,
    CharacterId::Fruit,
];

pub const FANTASY_CHARACTERS: [CharacterId; 6] = [
    CharacterId::Slime,
    CharacterId::Dino,
    CharacterId::Ghost,
    CharacterId::Mushroom,
    CharacterId::Dragon,
    CharacterId::Robot,
];

pub const COZY_CHARACTERS: [CharacterId; 6] = [
    CharacterId::Capybara,
    CharacterId::Frog,
    CharacterId::Duck,
    CharacterId::Shiba,
    CharacterId::Axolotl,
    CharacterId::Penguin,
];

pub const MYTHIC_CHARACTERS: [CharacterId; 6] = [
    CharacterId::Kitsune,
    CharacterId::Phoenix,
    CharacterId::Unicorn,
    CharacterId::Yeti,
    CharacterId::Kraken,
    CharacterId::Pegasus,
];

pub const OCEAN_CHARACTERS: [CharacterId; 6] = [
    CharacterId::Whale,
    CharacterId::Octopus,
    CharacterId::Shark,
    CharacterId::Jellyfish,
    CharacterId::Crab,
    CharacterId::Seal,
];

pub const ELEMENT_CHARACTERS: [CharacterId; 6] = [
    CharacterId::Ember,
    CharacterId::Droplet,
    CharacterId::Sprout,
    CharacterId::Spark,
    CharacterId::Frost,
    CharacterId::Nimbus,
];

pub const SPACE_CHARACTERS: [CharacterId; 6] = [
    CharacterId::Astronaut,
    CharacterId::Alien,
    CharacterId::Ufo,
    CharacterId::Star,
    CharacterId::Saturn,
    CharacterId::Moon,
];

pub const CHARACTER_ORDER: [CharacterId; 48] = [
    CharacterId::Bear,
    CharacterId::OrangeCat,
    CharacterId::Caterpillar,
    CharacterId::Turtle,
    CharacterId::Snail,
    CharacterId::Hedgehog,
    CharacterId::Bread,
    CharacterId::Milk,
    CharacterId::Egg,
    CharacterId::Veggie,
    CharacterId::Potato,
    CharacterId::Fruit,
    CharacterId::Slime,
    CharacterId::Dino,
    CharacterId::Ghost,
    CharacterId::Mushroom,
    CharacterId::Dragon,
    CharacterId::Robot,
    CharacterId::Capybara,
    CharacterId::Frog,
    CharacterId::Duck,
    CharacterId::Shiba,
    CharacterId::Axolotl,
    CharacterId::Penguin,
    CharacterId::Kitsune,
    CharacterId::Phoenix,
    CharacterId::Unicorn,
    CharacterId::Yeti,
    CharacterId::Kraken,
    CharacterId::Pegasus,
    CharacterId::Whale,
    CharacterId::Octopus,
    CharacterId::Shark,
    CharacterId::Jellyfish,
    CharacterId::Crab,
    CharacterId::Seal,
    CharacterId::Ember,
    CharacterId::Droplet,
    CharacterId::Sprout,
    CharacterId::Spark,
    CharacterId::Frost,
    CharacterId::Nimbus,
    CharacterId::Astronaut,
    CharacterId::Alien,
    CharacterId::Ufo,
    CharacterId::Star,
    CharacterId::Saturn,
    CharacterId::Moon,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PetSize {
    ExtraSmall,
    Small,
    Medium,
    Large,
}

impl PetSize {
    pub const ALL: [PetSize; 4] = [
        PetSize::ExtraSmall,
        PetSize::Small,
        PetSize::Medium,
        PetSize::Large,
    ];

    /// Exact half-integer render scales matching our 2x-upscaled 32x32 art grid (2 / 3 / 4 / 5 px per art-px).
    pub fn scale(self) -> f64 {
        match self {
            PetSize::ExtraSmall => 1.0,
            PetSize::Small => 1.5,
            PetSize::Medium => 2.0,
            PetSize::Large => 2.5,
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            PetSize::ExtraSmall => "XS",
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

/// Manages embedded PNG assets across all packs with lazy per-character decoding so RAM stays ultra-low.
pub struct AssetBank {
    masters: [RgbaImage; 48],
    loaded: HashMap<CharacterId, CharacterSprites>,
}

impl AssetBank {
    pub fn new() -> Self {
        let masters = [
            // Animals Pack
            decode_png(include_bytes!("../../../src/assets/bears/master/little-bear-master.png")),
            decode_png(include_bytes!("../../../src/assets/cats/master/orange-cat-master.png")),
            decode_png(include_bytes!("../../../src/assets/caterpillars/master/caterpillar-master.png")),
            decode_png(include_bytes!("../../../src/assets/turtles/master/turtle-master.png")),
            decode_png(include_bytes!("../../../src/assets/snails/master/snail-master.png")),
            decode_png(include_bytes!("../../../src/assets/hedgehogs/master/hedgehog-master.png")),
            // Food Pack
            decode_png(include_bytes!("../../../src/assets/food/bread/master/bread-master.png")),
            decode_png(include_bytes!("../../../src/assets/food/milk/master/milk-master.png")),
            decode_png(include_bytes!("../../../src/assets/food/egg/master/egg-master.png")),
            decode_png(include_bytes!("../../../src/assets/food/veggie/master/veggie-master.png")),
            decode_png(include_bytes!("../../../src/assets/food/potato/master/potato-master.png")),
            decode_png(include_bytes!("../../../src/assets/food/fruit/master/fruit-master.png")),
            // Fantasy Pack
            decode_png(include_bytes!("../../../src/assets/fantasy/slime/master/slime-master.png")),
            decode_png(include_bytes!("../../../src/assets/fantasy/dino/master/dino-master.png")),
            decode_png(include_bytes!("../../../src/assets/fantasy/ghost/master/ghost-master.png")),
            decode_png(include_bytes!("../../../src/assets/fantasy/mushroom/master/mushroom-master.png")),
            decode_png(include_bytes!("../../../src/assets/fantasy/dragon/master/dragon-master.png")),
            decode_png(include_bytes!("../../../src/assets/fantasy/robot/master/robot-master.png")),
            // Cozy Pack
            decode_png(include_bytes!("../../../src/assets/cozy/capybara/master/capybara-master.png")),
            decode_png(include_bytes!("../../../src/assets/cozy/frog/master/frog-master.png")),
            decode_png(include_bytes!("../../../src/assets/cozy/duck/master/duck-master.png")),
            decode_png(include_bytes!("../../../src/assets/cozy/shiba/master/shiba-master.png")),
            decode_png(include_bytes!("../../../src/assets/cozy/axolotl/master/axolotl-master.png")),
            decode_png(include_bytes!("../../../src/assets/cozy/penguin/master/penguin-master.png")),
            // Mythic Pack
            decode_png(include_bytes!("../../../src/assets/mythic/kitsune/master/kitsune-master.png")),
            decode_png(include_bytes!("../../../src/assets/mythic/phoenix/master/phoenix-master.png")),
            decode_png(include_bytes!("../../../src/assets/mythic/unicorn/master/unicorn-master.png")),
            decode_png(include_bytes!("../../../src/assets/mythic/yeti/master/yeti-master.png")),
            decode_png(include_bytes!("../../../src/assets/mythic/kraken/master/kraken-master.png")),
            decode_png(include_bytes!("../../../src/assets/mythic/pegasus/master/pegasus-master.png")),
            // Ocean Pack
            decode_png(include_bytes!("../../../src/assets/ocean/whale/master/whale-master.png")),
            decode_png(include_bytes!("../../../src/assets/ocean/octopus/master/octopus-master.png")),
            decode_png(include_bytes!("../../../src/assets/ocean/shark/master/shark-master.png")),
            decode_png(include_bytes!("../../../src/assets/ocean/jellyfish/master/jellyfish-master.png")),
            decode_png(include_bytes!("../../../src/assets/ocean/crab/master/crab-master.png")),
            decode_png(include_bytes!("../../../src/assets/ocean/seal/master/seal-master.png")),
            // Element Pack
            decode_png(include_bytes!("../../../src/assets/element/ember/master/ember-master.png")),
            decode_png(include_bytes!("../../../src/assets/element/droplet/master/droplet-master.png")),
            decode_png(include_bytes!("../../../src/assets/element/sprout/master/sprout-master.png")),
            decode_png(include_bytes!("../../../src/assets/element/spark/master/spark-master.png")),
            decode_png(include_bytes!("../../../src/assets/element/frost/master/frost-master.png")),
            decode_png(include_bytes!("../../../src/assets/element/nimbus/master/nimbus-master.png")),
            // Space Pack
            decode_png(include_bytes!("../../../src/assets/space/astronaut/master/astronaut-master.png")),
            decode_png(include_bytes!("../../../src/assets/space/alien/master/alien-master.png")),
            decode_png(include_bytes!("../../../src/assets/space/ufo/master/ufo-master.png")),
            decode_png(include_bytes!("../../../src/assets/space/star/master/star-master.png")),
            decode_png(include_bytes!("../../../src/assets/space/saturn/master/saturn-master.png")),
            decode_png(include_bytes!("../../../src/assets/space/moon/master/moon-master.png")),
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
    let info = reader
        .next_frame(&mut raw)
        .expect("embedded PNG frame decode failed");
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

macro_rules! standard_clips {
    ($base:literal, $idle_fps:expr, $walk_fps:expr, $sit_fps:expr, $happy_fps:expr, $drag_fps:expr) => {
        [
            ClipSpec { bytes: include_bytes!(concat!("../../../src/assets/", $base, "/idle/idle-sheet.png")), frame_count: 6, fps: $idle_fps, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!(concat!("../../../src/assets/", $base, "/walk/walk-sheet.png")), frame_count: 6, fps: $walk_fps, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!(concat!("../../../src/assets/", $base, "/sit/sit-sheet.png")), frame_count: 6, fps: $sit_fps, loop_clip: true, loop_start_frame: 2, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!(concat!("../../../src/assets/", $base, "/sleep/sleep-sheet.png")), frame_count: 6, fps: 3.5, loop_clip: true, loop_start_frame: 0, overlay_bytes: Some(include_bytes!(concat!("../../../src/assets/", $base, "/sleep/zzz-overlay.png"))), overlay_frames: 3, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!(concat!("../../../src/assets/", $base, "/jump/jump-sheet.png")), frame_count: 6, fps: 10.0, loop_clip: false, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!(concat!("../../../src/assets/", $base, "/happy/happy-sheet.png")), frame_count: 6, fps: $happy_fps, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!(concat!("../../../src/assets/", $base, "/drag/drag-sheet.png")), frame_count: 4, fps: $drag_fps, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
            ClipSpec { bytes: include_bytes!(concat!("../../../src/assets/", $base, "/fall/fall-sheet.png")), frame_count: 2, fps: 10.0, loop_clip: true, loop_start_frame: 0, overlay_bytes: None, overlay_frames: 0, overlay_fps: 2.5 },
        ]
    };
}

fn load_character(id: CharacterId) -> CharacterSprites {
    let specs = match id {
        // Pack 1: Animals
        CharacterId::Bear => standard_clips!("bears", 4.0, 8.0, 4.5, 7.0, 7.0),
        CharacterId::OrangeCat => standard_clips!("cats", 4.5, 8.5, 4.5, 7.5, 7.0),
        CharacterId::Caterpillar => standard_clips!("caterpillars", 4.5, 8.0, 4.5, 7.5, 7.5),
        CharacterId::Turtle => standard_clips!("turtles", 4.0, 7.0, 4.0, 7.0, 7.5),
        CharacterId::Snail => standard_clips!("snails", 4.0, 7.0, 4.0, 7.0, 7.0),
        CharacterId::Hedgehog => standard_clips!("hedgehogs", 4.5, 8.5, 4.5, 7.5, 7.5),
        // Pack 2: Food
        CharacterId::Bread => standard_clips!("food/bread", 4.5, 8.0, 4.5, 7.5, 7.5),
        CharacterId::Milk => standard_clips!("food/milk", 4.5, 8.0, 4.5, 7.5, 7.5),
        CharacterId::Egg => standard_clips!("food/egg", 4.5, 8.0, 4.5, 7.5, 7.5),
        CharacterId::Veggie => standard_clips!("food/veggie", 4.5, 8.0, 4.5, 7.5, 7.5),
        CharacterId::Potato => standard_clips!("food/potato", 4.5, 8.0, 4.5, 7.5, 7.5),
        CharacterId::Fruit => standard_clips!("food/fruit", 4.5, 8.0, 4.5, 7.5, 7.5),
        // Pack 3: Fantasy
        CharacterId::Slime => standard_clips!("fantasy/slime", 4.5, 8.0, 4.5, 7.5, 7.5),
        CharacterId::Dino => standard_clips!("fantasy/dino", 4.5, 8.0, 4.5, 7.5, 7.5),
        CharacterId::Ghost => standard_clips!("fantasy/ghost", 4.5, 7.5, 4.5, 7.5, 7.5),
        CharacterId::Mushroom => standard_clips!("fantasy/mushroom", 4.5, 8.0, 4.5, 7.5, 7.5),
        CharacterId::Dragon => standard_clips!("fantasy/dragon", 4.5, 8.5, 4.5, 7.5, 7.5),
        CharacterId::Robot => standard_clips!("fantasy/robot", 4.5, 8.0, 4.5, 7.5, 7.5),
        // Pack 4: Cozy
        CharacterId::Capybara => standard_clips!("cozy/capybara", 4.0, 7.5, 4.0, 7.0, 7.5),
        CharacterId::Frog => standard_clips!("cozy/frog", 4.5, 8.5, 4.5, 7.5, 7.5),
        CharacterId::Duck => standard_clips!("cozy/duck", 4.5, 8.5, 4.5, 7.5, 7.5),
        CharacterId::Shiba => standard_clips!("cozy/shiba", 4.5, 8.5, 4.5, 7.5, 7.5),
        CharacterId::Axolotl => standard_clips!("cozy/axolotl", 4.5, 8.0, 4.5, 7.5, 7.5),
        CharacterId::Penguin => standard_clips!("cozy/penguin", 4.5, 8.0, 4.5, 7.5, 7.5),
        // Pack 5: Mythic
        CharacterId::Kitsune => standard_clips!("mythic/kitsune", 4.5, 8.5, 4.5, 7.5, 7.5),
        CharacterId::Phoenix => standard_clips!("mythic/phoenix", 4.5, 8.5, 4.5, 7.5, 7.5),
        CharacterId::Unicorn => standard_clips!("mythic/unicorn", 4.5, 8.5, 4.5, 7.5, 7.5),
        CharacterId::Yeti => standard_clips!("mythic/yeti", 4.0, 7.5, 4.0, 7.0, 7.5),
        CharacterId::Kraken => standard_clips!("mythic/kraken", 4.5, 8.0, 4.5, 7.5, 7.5),
        CharacterId::Pegasus => standard_clips!("mythic/pegasus", 4.5, 8.5, 4.5, 7.5, 7.5),
        // Pack 6: Ocean
        CharacterId::Whale => standard_clips!("ocean/whale", 4.0, 7.5, 4.0, 7.0, 7.5),
        CharacterId::Octopus => standard_clips!("ocean/octopus", 4.5, 8.0, 4.5, 7.5, 7.5),
        CharacterId::Shark => standard_clips!("ocean/shark", 4.5, 8.5, 4.5, 7.5, 7.5),
        CharacterId::Jellyfish => standard_clips!("ocean/jellyfish", 4.0, 7.5, 4.0, 7.0, 7.5),
        CharacterId::Crab => standard_clips!("ocean/crab", 4.5, 8.5, 4.5, 7.5, 7.5),
        CharacterId::Seal => standard_clips!("ocean/seal", 4.0, 7.5, 4.0, 7.0, 7.5),
        // Pack 7: Element
        CharacterId::Ember => standard_clips!("element/ember", 5.0, 8.5, 4.5, 7.5, 7.5),
        CharacterId::Droplet => standard_clips!("element/droplet", 4.5, 8.0, 4.5, 7.5, 7.5),
        CharacterId::Sprout => standard_clips!("element/sprout", 4.5, 8.0, 4.5, 7.5, 7.5),
        CharacterId::Spark => standard_clips!("element/spark", 5.0, 8.5, 4.5, 7.5, 7.5),
        CharacterId::Frost => standard_clips!("element/frost", 4.5, 8.0, 4.5, 7.5, 7.5),
        CharacterId::Nimbus => standard_clips!("element/nimbus", 4.0, 7.5, 4.0, 7.0, 7.5),
        // Pack 8: Space
        CharacterId::Astronaut => standard_clips!("space/astronaut", 4.5, 8.0, 4.5, 7.5, 7.5),
        CharacterId::Alien => standard_clips!("space/alien", 4.5, 8.5, 4.5, 7.5, 7.5),
        CharacterId::Ufo => standard_clips!("space/ufo", 5.0, 8.5, 4.5, 7.5, 7.5),
        CharacterId::Star => standard_clips!("space/star", 4.5, 8.0, 4.5, 7.5, 7.5),
        CharacterId::Saturn => standard_clips!("space/saturn", 4.0, 7.5, 4.0, 7.0, 7.5),
        CharacterId::Moon => standard_clips!("space/moon", 4.0, 7.5, 4.0, 7.0, 7.5),
    };

    CharacterSprites {
        clips: specs.map(decode_clip),
    }
}
