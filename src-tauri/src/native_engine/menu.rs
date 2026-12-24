use super::assets::{AssetBank, CharacterId, PetPack, PetSize, STAGE_HEIGHT, STAGE_WIDTH};
use super::canvas::PremulBgraCanvas;
use super::font::{
    draw_back_arrow, draw_bell_icon, draw_gear_icon, draw_star_icon, draw_text_logical,
    draw_treat_icon, measure_text_logical,
};
use super::prefs::MAX_PET_COUNT;
use super::toy_art::{draw_toy_art, ToyKind};
use super::updater::UpdateState;

const COL_BG: (u8, u8, u8) = (0xFF, 0xF6, 0xE5);
const COL_BORDER: (u8, u8, u8) = (0x3B, 0x23, 0x14);
const COL_DIVIDER: (u8, u8, u8) = (0xDF, 0xC3, 0x9A);
const COL_BTN: (u8, u8, u8) = (0xF7, 0xE9, 0xCF);
const COL_BTN_HOVER: (u8, u8, u8) = (0xFF, 0xE7, 0xB8);
const COL_BTN_SELECTED: (u8, u8, u8) = (0xF4, 0xCC, 0x7C);
const COL_SELECTED_RIM: (u8, u8, u8) = (0x9C, 0x5E, 0x37);
const COL_LABEL: (u8, u8, u8) = (0x78, 0x44, 0x25);
const COL_BADGE: (u8, u8, u8) = (0xE0, 0x5A, 0x47);

const MENU_WIDTH: f64 = 102.0;
const MENU_BOTTOM_MARGIN: f64 = 12.0;
const BORDER: f64 = 2.0;
const PAD: f64 = 4.0;
const GAP: f64 = 4.0;
const DIVIDER_H: f64 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuSide {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuView {
    Pets,
    Toys,
    Settings,
    Focus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    PrevPack,
    NextPack,
    SelectCharacter(CharacterId),
    CallAllPets,
    OpenToys,
    SelectToy(ToyKind),
    OpenSettings,
    OpenFocus,
    BackToPets,
    DecPetCount,
    IncPetCount,
    SetPetSize(PetSize),
    ToggleSfx,
    ToggleTypingBuddy,
    StartFocus(u32),
    StopFocus,
    ToggleAutostart,
    CheckOrApplyUpdate,
}

impl MenuAction {
    pub fn tooltip(
        self,
        active_count: u8,
        sfx_enabled: bool,
        typing_enabled: bool,
        focus_active: bool,
        update_state: &UpdateState,
    ) -> &'static str {
        match self {
            MenuAction::PrevPack => "PREV PACK",
            MenuAction::NextPack => "NEXT PACK",
            MenuAction::SelectCharacter(id) => match id {
                CharacterId::Bear => "BEAR",
                CharacterId::OrangeCat => "ORANGE CAT",
                CharacterId::Caterpillar => "CATERPILLAR",
                CharacterId::Turtle => "TURTLE",
                CharacterId::Snail => "SNAIL",
                CharacterId::Hedgehog => "HEDGEHOG",
                CharacterId::Bread => "BREAD",
                CharacterId::Milk => "MILK CARTON",
                CharacterId::Egg => "EGG",
                CharacterId::Veggie => "BROCCOLI",
                CharacterId::Potato => "POTATO",
                CharacterId::Fruit => "STRAWBERRY",
                CharacterId::Slime => "SLIME",
                CharacterId::Dino => "DINO",
                CharacterId::Ghost => "GHOST",
                CharacterId::Mushroom => "MUSHROOM",
                CharacterId::Dragon => "DRAGON",
                CharacterId::Robot => "ROBOT",
                CharacterId::Capybara => "CAPYBARA",
                CharacterId::Frog => "FROG",
                CharacterId::Duck => "DUCK",
                CharacterId::Shiba => "SHIBA",
                CharacterId::Axolotl => "AXOLOTL",
                CharacterId::Penguin => "PENGUIN",
                CharacterId::Kitsune => "KITSUNE",
                CharacterId::Phoenix => "PHOENIX",
                CharacterId::Unicorn => "UNICORN",
                CharacterId::Yeti => "YETI",
                CharacterId::Kraken => "KRAKEN",
                CharacterId::Pegasus => "PEGASUS",
                CharacterId::Whale => "WHALE",
                CharacterId::Octopus => "OCTOPUS",
                CharacterId::Shark => "SHARK",
                CharacterId::Jellyfish => "JELLYFISH",
                CharacterId::Crab => "CRAB",
                CharacterId::Seal => "SEAL",
                CharacterId::Ember => "EMBER",
                CharacterId::Droplet => "DROPLET",
                CharacterId::Sprout => "SPROUT",
                CharacterId::Spark => "SPARK",
                CharacterId::Frost => "FROST",
                CharacterId::Nimbus => "NIMBUS",
                CharacterId::Astronaut => "ASTRONAUT",
                CharacterId::Alien => "ALIEN",
                CharacterId::Ufo => "UFO",
                CharacterId::Star => "STAR",
                CharacterId::Saturn => "SATURN",
                CharacterId::Moon => "MOON",
            },
            MenuAction::CallAllPets => "CALL ALL PETS",
            MenuAction::OpenToys => "SNACK / TOY",
            MenuAction::SelectToy(kind) => kind.label(),
            MenuAction::OpenSettings => "SETTINGS",
            MenuAction::OpenFocus => {
                if focus_active {
                    "FOCUS ACTIVE"
                } else {
                    "FOCUS TIMER"
                }
            }
            MenuAction::BackToPets => "BACK",
            MenuAction::DecPetCount => {
                if active_count <= 1 {
                    "MIN 1 PET"
                } else {
                    "LESS PETS"
                }
            }
            MenuAction::IncPetCount => {
                if active_count >= MAX_PET_COUNT {
                    "MAX 10 PETS"
                } else {
                    "MORE PETS"
                }
            }
            MenuAction::SetPetSize(PetSize::ExtraSmall) => "EXTRA SMALL",
            MenuAction::SetPetSize(PetSize::Small) => "SMALL SIZE",
            MenuAction::SetPetSize(PetSize::Medium) => "MEDIUM SIZE",
            MenuAction::SetPetSize(PetSize::Large) => "LARGE SIZE",
            MenuAction::ToggleSfx => {
                if sfx_enabled {
                    "MUTE 8-BIT SFX"
                } else {
                    "ENABLE 8-BIT SFX"
                }
            }
            MenuAction::ToggleTypingBuddy => {
                if typing_enabled {
                    "TYPING BUDDY ON"
                } else {
                    "TYPING BUDDY OFF"
                }
            }
            MenuAction::StartFocus(15) => "15M QUICK FOCUS",
            MenuAction::StartFocus(50) => "50M DEEP FOCUS",
            MenuAction::StartFocus(_) => "25M POMODORO",
            MenuAction::StopFocus => "STOP FOCUS",
            MenuAction::ToggleAutostart => "RUN AT LOGIN",
            MenuAction::CheckOrApplyUpdate => {
                if update_state.available_version().is_some() {
                    "INSTALL UPDATE"
                } else {
                    "CHECK UPDATE"
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LogicalRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl LogicalRect {
    pub fn contains(&self, px: f64, py: f64) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

pub struct MenuItemHit {
    pub rect: LogicalRect,
    pub action: MenuAction,
}

pub struct MenuLayout {
    pub panel: LogicalRect,
    pub items: Vec<MenuItemHit>,
    pub dividers_y: Vec<f64>,
    pub labels: Vec<(f64, f64, &'static str, (u8, u8, u8))>,
}

#[derive(Debug, Clone)]
pub struct PetMenuState {
    pub open: bool,
    pub side: MenuSide,
    pub view: MenuView,
    pub active_pack: PetPack,
    pub hovered: Option<MenuAction>,
}

impl Default for PetMenuState {
    fn default() -> Self {
        Self {
            open: false,
            side: MenuSide::Right,
            view: MenuView::Pets,
            active_pack: PetPack::Animals,
            hovered: None,
        }
    }
}

impl PetMenuState {
    pub fn open_on(&mut self, side: MenuSide, initial_pack: PetPack) {
        self.open = true;
        self.side = side;
        self.view = MenuView::Pets;
        self.active_pack = initial_pack;
        self.hovered = None;
    }

    pub fn close(&mut self) -> bool {
        if !self.open {
            return false;
        }
        self.open = false;
        self.view = MenuView::Pets;
        self.hovered = None;
        true
    }

    pub fn compute_layout(&self, pet_size: PetSize) -> MenuLayout {
        let edge_offset = match pet_size {
            PetSize::Large => 4.0,
            PetSize::Medium => 22.0,
            PetSize::Small => 36.0,
            PetSize::ExtraSmall => 50.0,
        };
        let panel_x = match self.side {
            MenuSide::Right => STAGE_WIDTH as f64 - edge_offset - MENU_WIDTH,
            MenuSide::Left => edge_offset,
        };
        let inner_x = panel_x + BORDER + PAD;
        let inner_w = MENU_WIDTH - (BORDER + PAD) * 2.0; // 90.0

        let mut items = Vec::with_capacity(12);
        let mut dividers_y = Vec::with_capacity(3);
        let mut labels = Vec::with_capacity(3);

        match self.view {
            MenuView::Pets => {
                // Height: border(4) + pad(8) + packNav(17) + gap(3) + 2*28+3(59) + gap(4) + div(2) + gap(4) + bottomRow(22) = 123
                let panel_h = 123.0;
                let panel_y = STAGE_HEIGHT as f64 - MENU_BOTTOM_MARGIN - panel_h;
                let mut cur_y = panel_y + BORDER + PAD;

                // Scalable Pet Pack navigator: [<] [ANIMAL/FOOD/FANTASY] [>]
                items.push(MenuItemHit {
                    rect: LogicalRect {
                        x: inner_x,
                        y: cur_y,
                        w: 18.0,
                        h: 17.0,
                    },
                    action: MenuAction::PrevPack,
                });
                let pack_lbl = self.active_pack.label();
                let (ptw, pth) = measure_text_logical(pack_lbl, 1.0);
                labels.push((
                    inner_x + 20.0 + (50.0 - ptw) * 0.5,
                    cur_y + (17.0 - pth) * 0.5,
                    pack_lbl,
                    COL_BORDER,
                ));
                items.push(MenuItemHit {
                    rect: LogicalRect {
                        x: inner_x + inner_w - 18.0,
                        y: cur_y,
                        w: 18.0,
                        h: 17.0,
                    },
                    action: MenuAction::NextPack,
                });
                cur_y += 17.0 + 3.0;

                // 3x2 icon-only pet grid for the active pack
                let chars = self.active_pack.characters();
                for (i, &ch_id) in chars.iter().enumerate() {
                    let col = (i % 3) as f64;
                    let row = (i / 3) as f64;
                    let bx = inner_x + col * (28.0 + 3.0);
                    let by = cur_y + row * (28.0 + 3.0);
                    items.push(MenuItemHit {
                        rect: LogicalRect {
                            x: bx,
                            y: by,
                            w: 28.0,
                            h: 28.0,
                        },
                        action: MenuAction::SelectCharacter(ch_id),
                    });
                }

                cur_y += 28.0 * 2.0 + 3.0 + GAP;
                dividers_y.push(cur_y);
                cur_y += DIVIDER_H + GAP;

                // Bottom row: [⚙ SET] (40px) + [Bell -> Call All] (22px) + [Donut -> Snack/Toy] (22px) = 90px
                items.push(MenuItemHit {
                    rect: LogicalRect {
                        x: inner_x,
                        y: cur_y,
                        w: 40.0,
                        h: 22.0,
                    },
                    action: MenuAction::OpenSettings,
                });
                items.push(MenuItemHit {
                    rect: LogicalRect {
                        x: inner_x + 43.0,
                        y: cur_y,
                        w: 22.0,
                        h: 22.0,
                    },
                    action: MenuAction::CallAllPets,
                });
                items.push(MenuItemHit {
                    rect: LogicalRect {
                        x: inner_x + 68.0,
                        y: cur_y,
                        w: 22.0,
                        h: 22.0,
                    },
                    action: MenuAction::OpenToys,
                });

                MenuLayout {
                    panel: LogicalRect {
                        x: panel_x,
                        y: panel_y,
                        w: MENU_WIDTH,
                        h: panel_h,
                    },
                    items,
                    dividers_y,
                    labels,
                }
            }
            MenuView::Toys => {
                let panel_h = 98.0;
                let panel_y = STAGE_HEIGHT as f64 - MENU_BOTTOM_MARGIN - panel_h;
                let mut cur_y = panel_y + BORDER + PAD;

                items.push(MenuItemHit {
                    rect: LogicalRect {
                        x: inner_x,
                        y: cur_y,
                        w: 20.0,
                        h: 17.0,
                    },
                    action: MenuAction::BackToPets,
                });
                labels.push((inner_x + 26.0, cur_y + 5.0, "THROW", COL_BORDER));

                cur_y += 17.0 + GAP;
                dividers_y.push(cur_y);
                cur_y += DIVIDER_H + GAP;

                for (i, &toy_kind) in ToyKind::ALL.iter().enumerate() {
                    let col = (i % 3) as f64;
                    let row = (i / 3) as f64;
                    items.push(MenuItemHit {
                        rect: LogicalRect {
                            x: inner_x + col * (28.0 + 3.0),
                            y: cur_y + row * (28.0 + 3.0),
                            w: 28.0,
                            h: 28.0,
                        },
                        action: MenuAction::SelectToy(toy_kind),
                    });
                }

                MenuLayout {
                    panel: LogicalRect {
                        x: panel_x,
                        y: panel_y,
                        w: MENU_WIDTH,
                        h: panel_h,
                    },
                    items,
                    dividers_y,
                    labels,
                }
            }
            MenuView::Settings => {
                // Compact 144px card fitting Header + PET + SIZE + [SFX|FOCUS] + STARTUP + UPDATE + top tooltip room
                let panel_h = 144.0;
                let panel_y = STAGE_HEIGHT as f64 - 2.0 - panel_h;
                let mut cur_y = panel_y + BORDER + 2.0;

                items.push(MenuItemHit {
                    rect: LogicalRect {
                        x: inner_x,
                        y: cur_y,
                        w: 20.0,
                        h: 15.0,
                    },
                    action: MenuAction::BackToPets,
                });
                labels.push((inner_x + 25.0, cur_y + 4.0, "SETTING", COL_BORDER));

                cur_y += 15.0 + 2.0;
                dividers_y.push(cur_y);
                cur_y += DIVIDER_H + 2.0;

                // PET count stepper: [-]  N/10  [+]  (22 + 3 + 40 + 3 + 22 = 90)
                labels.push((inner_x + 1.0, cur_y, "PET", COL_LABEL));
                cur_y += 7.0 + 2.0;
                items.push(MenuItemHit {
                    rect: LogicalRect {
                        x: inner_x,
                        y: cur_y,
                        w: 22.0,
                        h: 17.0,
                    },
                    action: MenuAction::DecPetCount,
                });
                items.push(MenuItemHit {
                    rect: LogicalRect {
                        x: inner_x + inner_w - 22.0,
                        y: cur_y,
                        w: 22.0,
                        h: 17.0,
                    },
                    action: MenuAction::IncPetCount,
                });

                cur_y += 17.0 + 2.0;
                dividers_y.push(cur_y);
                cur_y += DIVIDER_H + 2.0;

                // SIZE: XS / S / M / L  (4 * 21 + 3 * 2 = 90)
                labels.push((inner_x + 1.0, cur_y, "SIZE", COL_LABEL));
                cur_y += 7.0 + 2.0;
                for (i, size) in PetSize::ALL.into_iter().enumerate() {
                    items.push(MenuItemHit {
                        rect: LogicalRect {
                            x: inner_x + i as f64 * (21.0 + 2.0),
                            y: cur_y,
                            w: 21.0,
                            h: 17.0,
                        },
                        action: MenuAction::SetPetSize(size),
                    });
                }

                cur_y += 17.0 + 2.0;
                dividers_y.push(cur_y);
                cur_y += DIVIDER_H + 2.0;

                // Side-by-side SFX + FOCUS quick toggles (43.5 + 3 + 43.5 = 90)
                let half_w = (inner_w - 3.0) * 0.5;
                items.push(MenuItemHit {
                    rect: LogicalRect {
                        x: inner_x,
                        y: cur_y,
                        w: half_w,
                        h: 15.0,
                    },
                    action: MenuAction::ToggleSfx,
                });
                items.push(MenuItemHit {
                    rect: LogicalRect {
                        x: inner_x + half_w + 3.0,
                        y: cur_y,
                        w: half_w,
                        h: 15.0,
                    },
                    action: MenuAction::OpenFocus,
                });

                cur_y += 15.0 + 2.0;

                // Side-by-side TYPING BUDDY + STARTUP (Run at Login) toggles
                items.push(MenuItemHit {
                    rect: LogicalRect {
                        x: inner_x,
                        y: cur_y,
                        w: half_w,
                        h: 15.0,
                    },
                    action: MenuAction::ToggleTypingBuddy,
                });
                items.push(MenuItemHit {
                    rect: LogicalRect {
                        x: inner_x + half_w + 3.0,
                        y: cur_y,
                        w: half_w,
                        h: 15.0,
                    },
                    action: MenuAction::ToggleAutostart,
                });

                cur_y += 15.0 + 2.0;

                // 1-Click Update button
                items.push(MenuItemHit {
                    rect: LogicalRect {
                        x: inner_x,
                        y: cur_y,
                        w: inner_w,
                        h: 15.0,
                    },
                    action: MenuAction::CheckOrApplyUpdate,
                });

                MenuLayout {
                    panel: LogicalRect {
                        x: panel_x,
                        y: panel_y,
                        w: MENU_WIDTH,
                        h: panel_h,
                    },
                    items,
                    dividers_y,
                    labels,
                }
            }
            MenuView::Focus => {
                // Dedicated Focus Timer & Daily Streak card: Header + TODAY ★ N + [15M][25M][50M] + [START/STOP]
                let panel_h = 98.0;
                let panel_y = STAGE_HEIGHT as f64 - MENU_BOTTOM_MARGIN - panel_h;
                let mut cur_y = panel_y + BORDER + PAD;

                items.push(MenuItemHit {
                    rect: LogicalRect {
                        x: inner_x,
                        y: cur_y,
                        w: 20.0,
                        h: 17.0,
                    },
                    action: MenuAction::OpenSettings,
                });
                labels.push((inner_x + 26.0, cur_y + 5.0, "FOCUS", COL_BORDER));

                cur_y += 17.0 + 3.0;
                dividers_y.push(cur_y);
                cur_y += DIVIDER_H + 3.0;

                // Streak row reserved (rendered directly with star icon + count)
                cur_y += 11.0 + 3.0;
                dividers_y.push(cur_y);
                cur_y += DIVIDER_H + 4.0;

                // 15M / 25M / 50M quick duration pills (3 * 28 + 2 * 3 = 90)
                for (i, mins) in [15u32, 25, 50].into_iter().enumerate() {
                    items.push(MenuItemHit {
                        rect: LogicalRect {
                            x: inner_x + i as f64 * (28.0 + 3.0),
                            y: cur_y,
                            w: 28.0,
                            h: 19.0,
                        },
                        action: MenuAction::StartFocus(mins),
                    });
                }

                cur_y += 19.0 + 4.0;

                // Stop / Quick Start primary bar
                items.push(MenuItemHit {
                    rect: LogicalRect {
                        x: inner_x,
                        y: cur_y,
                        w: inner_w,
                        h: 18.0,
                    },
                    action: MenuAction::StopFocus,
                });

                MenuLayout {
                    panel: LogicalRect {
                        x: panel_x,
                        y: panel_y,
                        w: MENU_WIDTH,
                        h: panel_h,
                    },
                    items,
                    dividers_y,
                    labels,
                }
            }
        }
    }

    pub fn hit_test(&self, pet_size: PetSize, lx: f64, ly: f64) -> (bool, Option<MenuAction>) {
        if !self.open {
            return (false, None);
        }
        let layout = self.compute_layout(pet_size);
        let in_panel = layout.panel.contains(lx, ly);
        if !in_panel {
            return (false, None);
        }
        for item in &layout.items {
            if item.rect.contains(lx, ly) {
                return (true, Some(item.action));
            }
        }
        (true, None)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &self,
        canvas: &mut PremulBgraCanvas<'_>,
        assets: &AssetBank,
        active_char: CharacterId,
        active_count: u8,
        active_size: PetSize,
        sfx_enabled: bool,
        typing_enabled: bool,
        focus_badge: Option<&str>,
        focus_work_mins: u32,
        focus_streak: u32,
        autostart_enabled: bool,
        update_state: &UpdateState,
    ) {
        if !self.open {
            return;
        }
        let layout = self.compute_layout(active_size);
        let p = layout.panel;

        // Hard cozy pixel drop shadow (+2, +2)
        canvas.fill_rect_logical(p.x + 2.0, p.y + 2.0, p.w, p.h, COL_BORDER);
        canvas.fill_rect_logical(p.x, p.y, p.w, p.h, COL_BG);
        canvas.stroke_rect_logical(p.x, p.y, p.w, p.h, BORDER, COL_BORDER);

        let inner_x = p.x + BORDER + PAD + 1.0;
        let div_w = p.w - (BORDER + PAD + 1.0) * 2.0;
        for &dy in &layout.dividers_y {
            canvas.fill_rect_logical(inner_x, dy, div_w, DIVIDER_H, COL_DIVIDER);
        }

        for &(lx, ly, text, color) in &layout.labels {
            draw_text_logical(canvas, text, lx, ly, 1.0, color);
        }

        let focus_active = focus_badge.is_some();
        let mut hovered_rect: Option<(LogicalRect, MenuAction)> = None;

        // Draw centered N/10 counter readout pill between [-] and [+] in Settings view
        if self.view == MenuView::Settings {
            if let Some(dec_item) = layout
                .items
                .iter()
                .find(|it| it.action == MenuAction::DecPetCount)
            {
                let rx = dec_item.rect.x + dec_item.rect.w + 3.0;
                let ry = dec_item.rect.y;
                let rw = 40.0;
                let rh = dec_item.rect.h;
                canvas.fill_rect_logical(rx, ry, rw, rh, COL_BTN_SELECTED);
                canvas.stroke_rect_logical(rx, ry, rw, rh, BORDER, COL_BORDER);
                canvas.stroke_rect_logical(
                    rx + BORDER,
                    ry + BORDER,
                    rw - BORDER * 2.0,
                    rh - BORDER * 2.0,
                    1.0,
                    COL_SELECTED_RIM,
                );
                let count_txt = format!("{active_count}/{MAX_PET_COUNT}");
                let (tw, th) = measure_text_logical(&count_txt, 1.0);
                draw_text_logical(
                    canvas,
                    &count_txt,
                    rx + (rw - tw) * 0.5,
                    ry + (rh - th) * 0.5,
                    1.0,
                    COL_BORDER,
                );
            }
        }

        // Draw Today's Focus Streak row (`★ TODAY: N`) in Focus sub-panel
        if self.view == MenuView::Focus {
            let streak_y = p.y + BORDER + PAD + 17.0 + 3.0 + DIVIDER_H + 5.0;
            let streak_txt = format!("TODAY: {focus_streak}");
            let (tw, th) = measure_text_logical(&streak_txt, 1.0);
            let total_w = 7.0 + 4.0 + tw;
            let sx = p.x + (p.w - total_w) * 0.5;
            draw_star_icon(canvas, sx, streak_y, 1.0);
            draw_text_logical(
                canvas,
                &streak_txt,
                sx + 11.0,
                streak_y + (7.0 - th) * 0.5,
                1.0,
                COL_BORDER,
            );
        }

        for item in &layout.items {
            let r = item.rect;
            let is_disabled = match item.action {
                MenuAction::DecPetCount => active_count <= 1,
                MenuAction::IncPetCount => active_count >= MAX_PET_COUNT,
                MenuAction::StopFocus => !focus_active,
                _ => false,
            };
            let is_selected = match item.action {
                MenuAction::SelectCharacter(id) => id == active_char,
                MenuAction::SetPetSize(s) => s == active_size,
                MenuAction::ToggleSfx => sfx_enabled,
                MenuAction::ToggleTypingBuddy => typing_enabled,
                MenuAction::OpenFocus => focus_active,
                MenuAction::StartFocus(m) => focus_active && focus_work_mins == m,
                MenuAction::StopFocus => focus_active,
                MenuAction::ToggleAutostart => autostart_enabled,
                MenuAction::CheckOrApplyUpdate => update_state.available_version().is_some(),
                _ => false,
            };
            let is_hovered = self.hovered == Some(item.action);
            if is_hovered {
                hovered_rect = Some((r, item.action));
            }

            let bg = if is_selected {
                COL_BTN_SELECTED
            } else if is_hovered && !is_disabled {
                COL_BTN_HOVER
            } else {
                COL_BTN
            };

            canvas.fill_rect_logical(r.x, r.y, r.w, r.h, bg);
            canvas.stroke_rect_logical(r.x, r.y, r.w, r.h, BORDER, COL_BORDER);
            if is_selected {
                canvas.stroke_rect_logical(
                    r.x + BORDER,
                    r.y + BORDER,
                    r.w - BORDER * 2.0,
                    r.h - BORDER * 2.0,
                    1.0,
                    COL_SELECTED_RIM,
                );
            }

            match item.action {
                MenuAction::PrevPack => {
                    let (tw, th) = measure_text_logical("<", 1.0);
                    draw_text_logical(
                        canvas,
                        "<",
                        r.x + (r.w - tw) * 0.5,
                        r.y + (r.h - th) * 0.5,
                        1.0,
                        COL_BORDER,
                    );
                }
                MenuAction::NextPack => {
                    let (tw, th) = measure_text_logical(">", 1.0);
                    draw_text_logical(
                        canvas,
                        ">",
                        r.x + (r.w - tw) * 0.5,
                        r.y + (r.h - th) * 0.5,
                        1.0,
                        COL_BORDER,
                    );
                }
                MenuAction::SelectCharacter(id) => {
                    let icon = assets.master_icon(id);
                    canvas.blit_nearest_logical(icon, r.x + 2.0, r.y + 2.0, 24.0, 24.0, false);
                }
                MenuAction::CallAllPets => {
                    draw_bell_icon(
                        canvas,
                        r.x + (r.w - 9.0) * 0.5,
                        r.y + (r.h - 9.0) * 0.5,
                        1.0,
                    );
                }
                MenuAction::OpenToys => {
                    draw_treat_icon(
                        canvas,
                        r.x + (r.w - 9.0) * 0.5,
                        r.y + (r.h - 9.0) * 0.5,
                        1.0,
                    );
                }
                MenuAction::SelectToy(kind) => {
                    draw_toy_art(canvas, kind, r.x + 5.0, r.y + 5.0, 1.5);
                }
                MenuAction::OpenSettings => {
                    if self.view == MenuView::Focus {
                        draw_back_arrow(
                            canvas,
                            r.x + (r.w - 8.0) * 0.5,
                            r.y + (r.h - 8.0) * 0.5,
                            1.0,
                            COL_BORDER,
                        );
                    } else {
                        let (tw, th) = measure_text_logical("SET", 1.0);
                        let total_w = 10.0 + 2.0 + tw;
                        let sx = r.x + (r.w - total_w) * 0.5;
                        draw_gear_icon(canvas, sx, r.y + (r.h - 10.0) * 0.5, 1.0, COL_BORDER, bg);
                        draw_text_logical(
                            canvas,
                            "SET",
                            sx + 12.0,
                            r.y + (r.h - th) * 0.5,
                            1.0,
                            COL_BORDER,
                        );
                        if update_state.available_version().is_some() {
                            canvas.fill_rect_logical(r.x + r.w - 6.0, r.y + 3.0, 4.0, 4.0, COL_BADGE);
                        }
                    }
                }
                MenuAction::OpenFocus => {
                    let txt = focus_badge.unwrap_or("FOCUS");
                    let short = if txt.len() > 6 { "FOCUS" } else { txt };
                    let (tw, th) = measure_text_logical(short, 1.0);
                    draw_text_logical(
                        canvas,
                        short,
                        r.x + (r.w - tw) * 0.5,
                        r.y + (r.h - th) * 0.5,
                        1.0,
                        COL_BORDER,
                    );
                }
                MenuAction::StartFocus(mins) => {
                    let txt = match mins {
                        15 => "15M",
                        50 => "50M",
                        _ => "25M",
                    };
                    let (tw, th) = measure_text_logical(txt, 1.0);
                    draw_text_logical(
                        canvas,
                        txt,
                        r.x + (r.w - tw) * 0.5,
                        r.y + (r.h - th) * 0.5,
                        1.0,
                        COL_BORDER,
                    );
                }
                MenuAction::StopFocus => {
                    let owned;
                    let txt = if let Some(b) = focus_badge {
                        owned = format!("STOP {b}");
                        if owned.len() <= 13 {
                            owned.as_str()
                        } else {
                            "STOP FOCUS"
                        }
                    } else {
                        "PICK TIME"
                    };
                    let col = if focus_active { COL_BORDER } else { COL_DIVIDER };
                    let (tw, th) = measure_text_logical(txt, 1.0);
                    draw_text_logical(
                        canvas,
                        txt,
                        r.x + (r.w - tw) * 0.5,
                        r.y + (r.h - th) * 0.5,
                        1.0,
                        col,
                    );
                }
                MenuAction::BackToPets => {
                    draw_back_arrow(
                        canvas,
                        r.x + (r.w - 8.0) * 0.5,
                        r.y + (r.h - 8.0) * 0.5,
                        1.0,
                        COL_BORDER,
                    );
                }
                MenuAction::DecPetCount => {
                    let color = if active_count <= 1 {
                        COL_DIVIDER
                    } else {
                        COL_BORDER
                    };
                    let (tw, th) = measure_text_logical("-", 1.0);
                    draw_text_logical(
                        canvas,
                        "-",
                        r.x + (r.w - tw) * 0.5,
                        r.y + (r.h - th) * 0.5,
                        1.0,
                        color,
                    );
                }
                MenuAction::IncPetCount => {
                    let color = if active_count >= MAX_PET_COUNT {
                        COL_DIVIDER
                    } else {
                        COL_BORDER
                    };
                    let (tw, th) = measure_text_logical("+", 1.0);
                    draw_text_logical(
                        canvas,
                        "+",
                        r.x + (r.w - tw) * 0.5,
                        r.y + (r.h - th) * 0.5,
                        1.0,
                        color,
                    );
                }
                MenuAction::SetPetSize(s) => {
                    let txt = s.short_label();
                    let (tw, th) = measure_text_logical(txt, 1.0);
                    draw_text_logical(
                        canvas,
                        txt,
                        r.x + (r.w - tw) * 0.5,
                        r.y + (r.h - th) * 0.5,
                        1.0,
                        COL_BORDER,
                    );
                }
                MenuAction::ToggleSfx => {
                    let txt = if sfx_enabled { "SFX:ON" } else { "SFX" };
                    let (tw, th) = measure_text_logical(txt, 1.0);
                    draw_text_logical(
                        canvas,
                        txt,
                        r.x + (r.w - tw) * 0.5,
                        r.y + (r.h - th) * 0.5,
                        1.0,
                        COL_BORDER,
                    );
                }
                MenuAction::ToggleTypingBuddy => {
                    let txt = "TYPING";
                    let (tw, th) = measure_text_logical(txt, 1.0);
                    draw_text_logical(
                        canvas,
                        txt,
                        r.x + (r.w - tw) * 0.5,
                        r.y + (r.h - th) * 0.5,
                        1.0,
                        COL_BORDER,
                    );
                }
                MenuAction::ToggleAutostart => {
                    let txt = "START";
                    let (tw, th) = measure_text_logical(txt, 1.0);
                    draw_text_logical(
                        canvas,
                        txt,
                        r.x + (r.w - tw) * 0.5,
                        r.y + (r.h - th) * 0.5,
                        1.0,
                        COL_BORDER,
                    );
                }
                MenuAction::CheckOrApplyUpdate => {
                    let owned_label;
                    let txt: &str = match update_state {
                        UpdateState::Idle => "CHECK UPDATE",
                        UpdateState::Checking => "CHECKING...",
                        UpdateState::UpToDate => "UP TO DATE!",
                        UpdateState::Available { version, .. } => {
                            let candidate = format!("UPDATE {version}");
                            if candidate.len() <= 13 {
                                owned_label = candidate;
                                owned_label.as_str()
                            } else {
                                "UPDATE NOW!"
                            }
                        }
                        UpdateState::Downloading => "UPDATING...",
                        UpdateState::Failed(_) => "UPDATE ERR",
                    };
                    let (tw, th) = measure_text_logical(txt, 1.0);
                    draw_text_logical(
                        canvas,
                        txt,
                        r.x + (r.w - tw) * 0.5,
                        r.y + (r.h - th) * 0.5,
                        1.0,
                        COL_BORDER,
                    );
                }
            }
        }

        // Crisp dark-espresso hover tooltip pill cleanly above the menu card
        if let Some((_r, action)) = hovered_rect {
            let tip = action.tooltip(
                active_count,
                sfx_enabled,
                typing_enabled,
                focus_active,
                update_state,
            );
            let (tw, th) = measure_text_logical(tip, 1.0);
            let tip_w = tw + 10.0;
            let tip_h = th + 6.0;
            let panel_cx = p.x + p.w * 0.5;
            let tip_x = (panel_cx - tip_w * 0.5).clamp(4.0, STAGE_WIDTH as f64 - tip_w - 4.0);
            let tip_y = (p.y - tip_h - 4.0).max(2.0);

            canvas.fill_rect_logical(tip_x + 1.0, tip_y + 1.0, tip_w, tip_h, (0x23, 0x13, 0x0C));
            canvas.fill_rect_logical(tip_x, tip_y, tip_w, tip_h, COL_BORDER);
            canvas.stroke_rect_logical(
                tip_x + 1.0,
                tip_y + 1.0,
                tip_w - 2.0,
                tip_h - 2.0,
                1.0,
                COL_BTN_SELECTED,
            );
            let caret_x = panel_cx.clamp(tip_x + 4.0, tip_x + tip_w - 5.0);
            canvas.fill_rect_logical(caret_x - 2.0, tip_y + tip_h, 4.0, 1.0, COL_BORDER);
            canvas.fill_rect_logical(caret_x - 1.0, tip_y + tip_h + 1.0, 2.0, 1.0, COL_BORDER);

            draw_text_logical(canvas, tip, tip_x + 5.0, tip_y + 3.0, 1.0, COL_BG);
        }
    }
}
