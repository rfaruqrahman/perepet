use super::assets::{AssetBank, CharacterId, PetPack, PetSize, STAGE_HEIGHT, STAGE_WIDTH};
use super::canvas::PremulBgraCanvas;
use super::font::{
    draw_back_arrow, draw_gear_icon, draw_text_logical, draw_treat_icon, measure_text_logical,
};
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    SelectPack(PetPack),
    SelectCharacter(CharacterId),
    OpenToys,
    SelectToy(ToyKind),
    OpenSettings,
    BackToPets,
    SetPetCount(u8),
    SetPetSize(PetSize),
    ToggleAutostart,
    CheckOrApplyUpdate,
}

impl MenuAction {
    pub fn tooltip(self, update_state: &UpdateState) -> &'static str {
        match self {
            MenuAction::SelectPack(PetPack::Animals) => "ANIMAL PACK",
            MenuAction::SelectPack(PetPack::Food) => "FOOD PACK",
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
            },
            MenuAction::OpenToys => "SNACK / TOY",
            MenuAction::SelectToy(kind) => kind.label(),
            MenuAction::OpenSettings => "SETTINGS",
            MenuAction::BackToPets => "BACK",
            MenuAction::SetPetCount(1) => "1 PET",
            MenuAction::SetPetCount(2) => "2 PETS",
            MenuAction::SetPetCount(_) => "3 PETS",
            MenuAction::SetPetSize(PetSize::Small) => "SMALL SIZE",
            MenuAction::SetPetSize(PetSize::Medium) => "MEDIUM SIZE",
            MenuAction::SetPetSize(PetSize::Large) => "LARGE SIZE",
            MenuAction::ToggleAutostart => "WINDOWS STARTUP",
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
        };
        let panel_x = match self.side {
            MenuSide::Right => STAGE_WIDTH as f64 - edge_offset - MENU_WIDTH,
            MenuSide::Left => edge_offset,
        };
        let inner_x = panel_x + BORDER + PAD;
        let inner_w = MENU_WIDTH - (BORDER + PAD) * 2.0; // 90.0

        let mut items = Vec::with_capacity(10);
        let mut dividers_y = Vec::with_capacity(3);
        let mut labels = Vec::with_capacity(3);

        match self.view {
            MenuView::Pets => {
                // Height: border(4) + pad(8) + packTabs(17) + gap(3) + 2*28+3(59) + gap(4) + div(2) + gap(4) + bottomRow(22) = 123
                let panel_h = 123.0;
                let panel_y = STAGE_HEIGHT as f64 - MENU_BOTTOM_MARGIN - panel_h;
                let mut cur_y = panel_y + BORDER + PAD;

                // Top Pet Pack tabs: [ANIMAL] [FOOD]
                let tab_gap = 3.0;
                let tab_w = (inner_w - tab_gap) * 0.5;
                for (i, pack) in PetPack::ALL.into_iter().enumerate() {
                    items.push(MenuItemHit {
                        rect: LogicalRect {
                            x: inner_x + i as f64 * (tab_w + tab_gap),
                            y: cur_y,
                            w: tab_w,
                            h: 17.0,
                        },
                        action: MenuAction::SelectPack(pack),
                    });
                }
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

                // Bottom row: [⚙ SET] (63px) + [Donut -> Open Snack/Toy Picker] (24px)
                items.push(MenuItemHit {
                    rect: LogicalRect {
                        x: inner_x,
                        y: cur_y,
                        w: 63.0,
                        h: 22.0,
                    },
                    action: MenuAction::OpenSettings,
                });
                items.push(MenuItemHit {
                    rect: LogicalRect {
                        x: inner_x + 66.0,
                        y: cur_y,
                        w: 24.0,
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
                // Snack & Toy picker: [<-] THROW header + 3x2 icon-only snack/toy boxes!
                // Height: border(4) + pad(8) + header(17) + gap(4) + div(2) + gap(4) + 2*28+3(59) = 98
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

                // Row 1: Snacks (Donut, Cookie, Apple) | Row 2: Toys (Ball, Yarn, Star)
                for (i, &toy_kind) in ToyKind::ALL.iter().enumerate() {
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
                // Compact 142px card cleanly fitting Header + PET + SIZE + STARTUP + UPDATE + top tooltip room
                let panel_h = 142.0;
                let panel_y = STAGE_HEIGHT as f64 - 4.0 - panel_h;
                let mut cur_y = panel_y + BORDER + 3.0;

                // Back button [<-] + SETTING title
                items.push(MenuItemHit {
                    rect: LogicalRect {
                        x: inner_x,
                        y: cur_y,
                        w: 20.0,
                        h: 17.0,
                    },
                    action: MenuAction::BackToPets,
                });
                labels.push((inner_x + 25.0, cur_y + 5.0, "SETTING", COL_BORDER));

                cur_y += 17.0 + 3.0;
                dividers_y.push(cur_y);
                cur_y += DIVIDER_H + 3.0;

                // PET count section: 1 / 2 / 3
                labels.push((inner_x + 1.0, cur_y, "PET", COL_LABEL));
                cur_y += 7.0 + 2.0;
                for (i, count) in [1u8, 2, 3].into_iter().enumerate() {
                    let bx = inner_x + i as f64 * (28.0 + 3.0);
                    items.push(MenuItemHit {
                        rect: LogicalRect {
                            x: bx,
                            y: cur_y,
                            w: 28.0,
                            h: 19.0,
                        },
                        action: MenuAction::SetPetCount(count),
                    });
                }

                cur_y += 19.0 + 3.0;
                dividers_y.push(cur_y);
                cur_y += DIVIDER_H + 3.0;

                // SIZE section: S / M / L
                labels.push((inner_x + 1.0, cur_y, "SIZE", COL_LABEL));
                cur_y += 7.0 + 2.0;
                for (i, size) in PetSize::ALL.into_iter().enumerate() {
                    let bx = inner_x + i as f64 * (28.0 + 3.0);
                    items.push(MenuItemHit {
                        rect: LogicalRect {
                            x: bx,
                            y: cur_y,
                            w: 28.0,
                            h: 19.0,
                        },
                        action: MenuAction::SetPetSize(size),
                    });
                }

                cur_y += 19.0 + 3.0;
                dividers_y.push(cur_y);
                cur_y += DIVIDER_H + 3.0;

                // Windows Startup toggle button
                items.push(MenuItemHit {
                    rect: LogicalRect {
                        x: inner_x,
                        y: cur_y,
                        w: inner_w,
                        h: 17.0,
                    },
                    action: MenuAction::ToggleAutostart,
                });

                cur_y += 17.0 + 3.0;

                // 1-Click Update check / install button
                items.push(MenuItemHit {
                    rect: LogicalRect {
                        x: inner_x,
                        y: cur_y,
                        w: inner_w,
                        h: 17.0,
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

    pub fn render(
        &self,
        canvas: &mut PremulBgraCanvas<'_>,
        assets: &AssetBank,
        active_char: CharacterId,
        active_count: u8,
        active_size: PetSize,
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
        // Cream panel body + crisp dark-brown 2px border
        canvas.fill_rect_logical(p.x, p.y, p.w, p.h, COL_BG);
        canvas.stroke_rect_logical(p.x, p.y, p.w, p.h, BORDER, COL_BORDER);

        // Warm horizontal dividers
        let inner_x = p.x + BORDER + PAD + 1.0;
        let div_w = p.w - (BORDER + PAD + 1.0) * 2.0;
        for &dy in &layout.dividers_y {
            canvas.fill_rect_logical(inner_x, dy, div_w, DIVIDER_H, COL_DIVIDER);
        }

        // Section / header labels
        for &(lx, ly, text, color) in &layout.labels {
            draw_text_logical(canvas, text, lx, ly, 1.0, color);
        }

        let mut hovered_rect: Option<(LogicalRect, MenuAction)> = None;

        // Interactive buttons
        for item in &layout.items {
            let r = item.rect;
            let is_selected = match item.action {
                MenuAction::SelectPack(pack) => pack == self.active_pack,
                MenuAction::SelectCharacter(id) => id == active_char,
                MenuAction::SetPetCount(c) => c == active_count,
                MenuAction::SetPetSize(s) => s == active_size,
                MenuAction::ToggleAutostart => autostart_enabled,
                MenuAction::CheckOrApplyUpdate => update_state.available_version().is_some(),
                MenuAction::OpenSettings
                | MenuAction::BackToPets
                | MenuAction::OpenToys
                | MenuAction::SelectToy(_) => false,
            };
            let is_hovered = self.hovered == Some(item.action);
            if is_hovered {
                hovered_rect = Some((r, item.action));
            }

            let bg = if is_selected {
                COL_BTN_SELECTED
            } else if is_hovered {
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
                MenuAction::SelectPack(pack) => {
                    let txt = pack.label();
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
                MenuAction::SelectCharacter(id) => {
                    let icon = assets.master_icon(id);
                    // Crisp 24x24 nearest-neighbor icon centered inside 28x28 button
                    canvas.blit_nearest_logical(icon, r.x + 2.0, r.y + 2.0, 24.0, 24.0, false);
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
                    // Crisp 18x18 pixel snack/toy icon centered inside 28x28 button
                    draw_toy_art(canvas, kind, r.x + 5.0, r.y + 5.0, 1.5);
                }
                MenuAction::OpenSettings => {
                    let (tw, th) = measure_text_logical("SET", 1.0);
                    let total_w = 10.0 + 4.0 + tw;
                    let sx = r.x + (r.w - total_w) * 0.5;
                    draw_gear_icon(canvas, sx, r.y + (r.h - 10.0) * 0.5, 1.0, COL_BORDER, bg);
                    draw_text_logical(
                        canvas,
                        "SET",
                        sx + 14.0,
                        r.y + (r.h - th) * 0.5,
                        1.0,
                        COL_BORDER,
                    );
                    // Gentle cozy notification dot when a newer version is ready!
                    if update_state.available_version().is_some() {
                        canvas.fill_rect_logical(r.x + r.w - 7.0, r.y + 4.0, 4.0, 4.0, COL_BADGE);
                    }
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
                MenuAction::SetPetCount(c) => {
                    let txt = match c {
                        1 => "1",
                        2 => "2",
                        _ => "3",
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
                MenuAction::ToggleAutostart => {
                    let txt = if autostart_enabled {
                        "STARTUP: ON"
                    } else {
                        "STARTUP: OFF"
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

        // Render crisp dark-espresso hover tooltip pill cleanly above the menu card (never covering icons!)
        if let Some((_r, action)) = hovered_rect {
            let tip = action.tooltip(update_state);
            let (tw, th) = measure_text_logical(tip, 1.0);
            let tip_w = tw + 10.0;
            let tip_h = th + 6.0; // 13.0 logical px
            let panel_cx = p.x + p.w * 0.5;
            let tip_x = (panel_cx - tip_w * 0.5).clamp(4.0, STAGE_WIDTH as f64 - tip_w - 4.0);
            let tip_y = (p.y - tip_h - 4.0).max(2.0);

            // Hard pixel drop shadow + espresso pill + warm gold inner rim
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
            // Tiny downward pointer caret aimed cleanly at the top edge of the menu card
            let caret_x = panel_cx.clamp(tip_x + 4.0, tip_x + tip_w - 5.0);
            canvas.fill_rect_logical(caret_x - 2.0, tip_y + tip_h, 4.0, 1.0, COL_BORDER);
            canvas.fill_rect_logical(caret_x - 1.0, tip_y + tip_h + 1.0, 2.0, 1.0, COL_BORDER);

            draw_text_logical(canvas, tip, tip_x + 5.0, tip_y + 3.0, 1.0, COL_BG);
        }
    }
}
