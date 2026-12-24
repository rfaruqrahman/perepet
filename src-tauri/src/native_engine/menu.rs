use super::assets::{AssetBank, CharacterId, PetSize, CHARACTER_ORDER, STAGE_HEIGHT, STAGE_WIDTH};
use super::canvas::PremulBgraCanvas;
use super::font::{draw_back_arrow, draw_gear_icon, draw_text_logical, measure_text_logical};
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
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    SelectCharacter(CharacterId),
    OpenSettings,
    BackToPets,
    SetPetCount(u8),
    SetPetSize(PetSize),
    ToggleAutostart,
    CheckOrApplyUpdate,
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
    pub hovered: Option<MenuAction>,
}

impl Default for PetMenuState {
    fn default() -> Self {
        Self {
            open: false,
            side: MenuSide::Right,
            view: MenuView::Pets,
            hovered: None,
        }
    }
}

impl PetMenuState {
    pub fn open_on(&mut self, side: MenuSide) {
        self.open = true;
        self.side = side;
        self.view = MenuView::Pets;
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

        let mut items = Vec::with_capacity(8);
        let mut dividers_y = Vec::with_capacity(2);
        let mut labels = Vec::with_capacity(3);

        match self.view {
            MenuView::Pets => {
                // Height: border(4) + pad(8) + 2*28(56) + gridGap(3) + gap(4) + div(2) + gap(4) + btn(22) = 103
                let panel_h = 103.0;
                let panel_y = STAGE_HEIGHT as f64 - MENU_BOTTOM_MARGIN - panel_h;
                let mut cur_y = panel_y + BORDER + PAD;

                // 3x2 icon-only pet grid
                for (i, &ch_id) in CHARACTER_ORDER.iter().enumerate() {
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

                // Full-width Setting button
                items.push(MenuItemHit {
                    rect: LogicalRect {
                        x: inner_x,
                        y: cur_y,
                        w: inner_w,
                        h: 22.0,
                    },
                    action: MenuAction::OpenSettings,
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
            MenuView::Settings => {
                // Compact 142px card cleanly fitting Header + PET + SIZE + STARTUP + UPDATE inside 164px stage
                let panel_h = 142.0;
                let panel_y = STAGE_HEIGHT as f64 - 10.0 - panel_h;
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

        // Interactive buttons
        for item in &layout.items {
            let r = item.rect;
            let is_selected = match item.action {
                MenuAction::SelectCharacter(id) => id == active_char,
                MenuAction::SetPetCount(c) => c == active_count,
                MenuAction::SetPetSize(s) => s == active_size,
                MenuAction::ToggleAutostart => autostart_enabled,
                MenuAction::CheckOrApplyUpdate => update_state.available_version().is_some(),
                MenuAction::OpenSettings | MenuAction::BackToPets => false,
            };
            let is_hovered = self.hovered == Some(item.action);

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
                MenuAction::SelectCharacter(id) => {
                    let icon = assets.master_icon(id);
                    // Crisp 24x24 nearest-neighbor icon centered inside 28x28 button
                    canvas.blit_nearest_logical(icon, r.x + 2.0, r.y + 2.0, 24.0, 24.0, false);
                }
                MenuAction::OpenSettings => {
                    let (tw, th) = measure_text_logical("SETTING", 1.0);
                    let total_w = 10.0 + 5.0 + tw;
                    let sx = r.x + (r.w - total_w) * 0.5;
                    draw_gear_icon(canvas, sx, r.y + (r.h - 10.0) * 0.5, 1.0, COL_BORDER, bg);
                    draw_text_logical(
                        canvas,
                        "SETTING",
                        sx + 15.0,
                        r.y + (r.h - th) * 0.5,
                        1.0,
                        COL_BORDER,
                    );
                    // Gentle cozy notification dot when a newer version is ready!
                    if update_state.available_version().is_some() {
                        canvas.fill_rect_logical(r.x + r.w - 8.0, r.y + 4.0, 4.0, 4.0, COL_BADGE);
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
    }
}
