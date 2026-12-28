use super::*;
use crate::icons::icon;
use deck_domain::{ActionKind, KEY_ORDER, Key as PadKey, oled_label};
mod library;

pub(super) fn action_icon(kind: ActionKind) -> &'static str {
    use ActionKind::*;
    match kind {
        Hotkey => "keyboard",
        Text => "type",
        Application => "app-window",
        Url => "link",
        VolumeUp => "volume-2",
        VolumeDown => "volume-1",
        VolumeMute => "volume-x",
        PlayPause => "play",
        NextTrack => "skip-forward",
        PreviousTrack => "skip-back",
        DiscordMute => "mic-off",
        DiscordDeafen => "headphone-off",
        Delay => "timer",
        HomeAssistant => "house",
        Mode => "layers",
        ModeNext => "repeat",
    }
}

pub(super) fn glyph(k: &PadKey) -> &'static str {
    let Some(a) = k.actions.first() else {
        return "plus";
    };
    match a.kind {
        ActionKind::Hotkey if a.value.eq_ignore_ascii_case("ctrl+c") => "copy",
        ActionKind::Hotkey if a.value.eq_ignore_ascii_case("ctrl+v") => "clipboard",
        ActionKind::Application if a.value.eq_ignore_ascii_case("calc.exe") => "calculator",
        kind => action_icon(kind),
    }
}
pub(super) fn key_tint(k: &PadKey, index: u8) -> Color32 {
    if index != 0 {
        return tint(index);
    }
    match k.actions.first().map(|a| a.kind) {
        Some(ActionKind::HomeAssistant) => tint(3),
        None => MUTED,
        _ if k.id >= 7 => tint(2),
        _ if k.id >= 4 => tint(1),
        _ => MINT,
    }
}

fn section(ui: &mut Ui, r: Rect, draw: impl FnOnce(&mut Ui)) {
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(r)
            .layout(Layout::top_down(Align::Min)),
        |ui| {
            ui.shrink_clip_rect(r);
            draw(ui);
        },
    );
}

fn caption(p: &Painter, r: Rect, label: &str, font: FontId, color: Color32) {
    let mut job = text::LayoutJob::simple(label.to_owned(), font, color, r.width().max(1.));
    job.wrap.max_rows = 1;
    let galley = p.layout_job(job);
    p.with_clip_rect(r).galley(
        pos2(r.left(), r.center().y - galley.size().y / 2.),
        galley,
        color,
    );
}

impl Studio {
    pub(super) fn deck_page(&mut self, ui: &mut Ui) {
        let area = ui.available_rect_before_wrap();
        let sidebar = (area.width() * 0.368).clamp(316., 530.);
        let mid = area.right() - sidebar;
        let stage = Rect::from_min_max(area.min, pos2(mid, area.bottom()));
        let pane = Rect::from_min_max(pos2(mid, area.top()), area.max);
        ui.painter().rect_filled(pane, 0, PANEL);
        let compact = area.height() < 700. || area.width() < 1120.;
        let margin = if compact { 13. } else { 23. };
        let modes = Rect::from_min_size(
            stage.min + Vec2::splat(margin),
            vec2(stage.width() - 2. * margin, if compact { 48. } else { 58. }),
        );
        let body = Rect::from_min_max(pos2(stage.left(), modes.bottom()), stage.max);
        if !self.mapping_table {
            let paint = ui.painter().with_clip_rect(stage);
            let center = stage.center();
            for y in 0..(stage.height() / 22.) as i32 {
                for x in 0..(stage.width() / 22.) as i32 {
                    let pos = stage.min + vec2(x as f32 * 22. + 11., y as f32 * 22. + 11.);
                    paint.circle_filled(
                        pos,
                        0.9,
                        if center.distance(pos) < 320. {
                            LINE
                        } else {
                            CARD
                        },
                    );
                }
            }
        }
        ui.painter()
            .rect(modes, 12, PANEL, stroke(1., LINE), StrokeKind::Inside);
        section(ui, modes.shrink2(vec2(7., 6.)), |ui| self.modes(ui));
        section(ui, body, |ui| {
            if self.mapping_table {
                self.table(ui, body.shrink(margin));
            } else {
                self.hardware(ui, body);
            }
        });
        section(ui, pane.shrink(margin), |ui| self.actions_panel(ui));
    }

    fn modes(&mut self, ui: &mut Ui) {
        let r = ui.available_rect_before_wrap();
        let narrow = r.width() < 660.;
        let active = self.profile().id == self.saved.active_profile;
        let hardware = self.profile < 8;
        let right_width = if narrow {
            175.
        } else if active {
            316.
        } else {
            347.
        };
        let tabs = Rect::from_min_max(r.min, r.max - vec2(right_width, 0.));
        let controls = Rect::from_min_max(pos2(tabs.right() + 6., r.top()), r.max);
        let n = self.draft.profiles.len();
        if n > 3 || narrow {
            section(ui, tabs, |ui| {
                ui.horizontal_centered(|ui| {
                    let name = format!("{:02}  {}", self.profile + 1, self.profile().name);
                    let mut selected = self.profile;
                    ComboBox::from_id_salt("modes")
                        .width(ui.available_width() - 3.)
                        .truncate()
                        .selected_text(RichText::new(name).color(MINT).font(bold(14.)))
                        .show_ui(ui, |ui| {
                            for (i, p) in self.draft.profiles.iter().enumerate() {
                                ui.selectable_value(
                                    &mut selected,
                                    i,
                                    format!("{:02}  {}", i + 1, p.name),
                                );
                            }
                        });
                    self.select_profile(selected);
                });
            });
        } else {
            for i in 0..n {
                let selected = i == self.profile;
                let width = tabs.width() / n as f32;
                let tab = Rect::from_min_size(
                    tabs.min + vec2(width * i as f32, 0.),
                    vec2(width - 3., r.height()),
                );
                let label = format!("{:02}   {}", i + 1, self.draft.profiles[i].name);
                let response = ui.put(tab, Button::new("").frame(false));
                response.widget_info(|| {
                    WidgetInfo::selected(
                        WidgetType::SelectableLabel,
                        ui.is_enabled(),
                        selected,
                        &label,
                    )
                });
                if selected || response.hovered() || response.has_focus() {
                    ui.painter()
                        .rect_filled(tab, 7, if selected { SELECTED } else { LINE });
                }
                caption(
                    ui.painter(),
                    tab.shrink2(vec2(9., 0.)),
                    &label,
                    bold(14.),
                    if selected { MINT } else { MUTED },
                );
                if response.on_hover_text(label).clicked() {
                    self.select_profile(i);
                }
            }
        }
        section(ui, controls, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 5.;
                ui.spacing_mut().button_padding.x = 5.;
                if ui
                    .add_enabled(n < 12, Button::new("+").min_size(Vec2::splat(30.)))
                    .on_hover_text("Νέο mode")
                    .clicked()
                {
                    self.add_profile(false);
                }
                if !narrow && hardware {
                    ui.add_space(6.);
                    ui.label(
                        RichText::new(format!("K9 + K{}", self.profile + 1))
                            .monospace()
                            .size(13.)
                            .color(MUTED),
                    );
                }
                if !hardware {
                    if ui
                        .button("Θέση")
                        .on_hover_text("Αντιστοίχιση σε θέση")
                        .clicked()
                    {
                        self.page = Page::Settings;
                    }
                } else if active {
                    ui.add_space(6.);
                    ui.label(RichText::new("Ενεργό").color(MINT).font(bold(13.)));
                } else if ui
                    .add_enabled(
                        !self.dirty(),
                        Button::new(if narrow {
                            "Επιλογή"
                        } else {
                            "Ενεργοποίηση"
                        }),
                    )
                    .on_disabled_hover_text("Αποθήκευσε πριν ενεργοποιήσεις το mode.")
                    .clicked()
                {
                    self.send(Command::Activate(self.profile().id.clone()));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (name, ic) = if self.mapping_table {
                        ("Διάταξη", "layout-grid")
                    } else {
                        ("Πίνακας", "table")
                    };
                    let toggle = if narrow {
                        let response = ui.add(Button::new("").min_size(Vec2::splat(32.)));
                        response
                            .widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, name));
                        icon(
                            ui,
                            Rect::from_center_size(response.rect.center(), Vec2::splat(17.)),
                            ic,
                            TEXT,
                        );
                        response.on_hover_text(name)
                    } else {
                        button_with_icon(ui, ic, name, 106., false)
                    };
                    if toggle.clicked() {
                        self.mapping_table = !self.mapping_table;
                    }
                });
            });
        });
    }

    fn hardware(&mut self, ui: &mut Ui, r: Rect) {
        let size = vec2((r.width() - 52.).min(610.), (r.height() - 68.).min(645.));
        let body = Rect::from_center_size(r.center() - vec2(0., 11.), size);
        let scale = (size.y / 645.).clamp(0.55, 1.);
        let bezel = 26. * scale;
        let gap = 15. * scale;
        let p = ui.painter();
        if r.width() - size.x > 145. {
            for sign in [-1., 1.] {
                for i in 0..5 {
                    let x = body.center().x + sign * (r.width() / 2. - 36. - 8. * i as f32);
                    p.rect_filled(
                        Rect::from_center_size(
                            pos2(x, body.center().y),
                            vec2(3., 68. + 26. * i as f32),
                        ),
                        1,
                        Color32::from_rgb(63, 73, 46),
                    );
                }
            }
        }
        p.rect_filled(body.translate(vec2(0., 9.)), 31, Color32::BLACK);
        p.rect_filled(body.shrink2(vec2(9., 0.)).translate(vec2(0., 5.)), 28, MINT);
        p.rect(
            body,
            28,
            Color32::from_rgb(45, 47, 54),
            stroke(1.5, Color32::from_gray(89)),
            StrokeKind::Inside,
        );
        for x in [body.left() + 14., body.right() - 14.] {
            for y in [body.top() + 14., body.bottom() - 14.] {
                p.circle_filled(pos2(x, y), 4., BG);
                p.line_segment([pos2(x - 2., y), pos2(x + 2., y)], stroke(1., LINE));
            }
        }
        let inset = body.shrink(bezel);
        let oled = Rect::from_min_size(inset.min, vec2(inset.width(), 73. * scale));
        p.rect(
            oled,
            7,
            Color32::from_rgb(15, 23, 31),
            stroke(2., BG),
            StrokeKind::Inside,
        );
        let mode = oled_label(self.profile(), self.profile).to_uppercase();
        let x = oled.left() + 16.;
        p.text(
            pos2(x, oled.center().y - 12. * scale),
            Align2::LEFT_CENTER,
            format!("{:02}   {mode}", self.profile + 1),
            FontId::monospace((18. * scale).max(13.)),
            MINT,
        );
        let title = self
            .profile()
            .keys
            .iter()
            .find(|k| k.id == self.key)
            .map(|k| k.label.as_str())
            .unwrap_or_default();
        let y = oled.center().y + 13. * scale;
        let plot = oled.right() - oled.height() * 1.8;
        caption(
            p,
            Rect::from_min_max(pos2(x, y - 10.), pos2(plot - 10., y + 10.)),
            &format!("K{}  {}", self.key, title.to_uppercase()),
            FontId::monospace((14. * scale).max(11.)),
            MINT,
        );
        let bitmap = &self.art.keys[self.key as usize - 1].frames[0].bitmap;
        if bitmap.iter().any(|b| *b != 0) {
            let px = oled.height() * 0.012;
            for dy in 14..64 {
                for dx in 0..128 {
                    if deck_domain::artwork::pixel(bitmap, dx, dy) {
                        let corner = pos2(
                            plot + dx as f32 * px,
                            oled.center().y + (dy as f32 - 39.) * px,
                        );
                        p.rect_filled(Rect::from_min_size(corner, Vec2::splat(px)), 0, MINT);
                    }
                }
            }
        } else {
            // Decorative motif, deliberately static: there is no level telemetry.
            for j in 0..28 {
                let h = 2.
                    + (8. * (j as f32 * 0.73).sin() * (j as f32 * 0.29).cos()).abs() * 3. * scale;
                p.rect_filled(
                    Rect::from_center_size(
                        pos2(plot + 4. * j as f32 * scale, oled.center().y),
                        vec2(2., h),
                    ),
                    1,
                    MINT,
                );
            }
        }
        let width = (inset.width() - 2. * gap) / 3.;
        let top = oled.bottom() + 26. * scale;
        let height = (inset.bottom() - top - 87. * scale - 2. * gap) / 3.;
        let cy = inset.bottom() - 36. * scale;
        for (i, name) in ["MASTER", "APP 01", "APP 02"].iter().enumerate() {
            let c = pos2(inset.left() + width / 2. + i as f32 * (width + gap), cy);
            let rad = 25. * scale;
            p.circle_filled(c + vec2(0., 3.), rad + 1., BG);
            p.circle(
                c,
                rad,
                Color32::from_gray(62),
                stroke(1., Color32::from_gray(104)),
            );
            p.circle_stroke(c, rad * 0.8, stroke(1., Color32::from_gray(92)));
            p.line_segment(
                [c - vec2(0., rad * 0.9), c - vec2(0., rad * 0.42)],
                stroke(2., MUTED),
            );
            p.text(
                c + vec2(0., rad + 4.),
                Align2::CENTER_TOP,
                name,
                FontId::monospace(11.),
                MUTED,
            );
        }
        p.text(
            pos2(body.center().x, body.bottom() + 24.),
            Align2::CENTER_CENTER,
            "Προεπισκόπηση ποτενσιόμετρων",
            FontId::proportional(13.),
            MUTED,
        );
        for (i, id) in KEY_ORDER.iter().enumerate() {
            let point = pos2(
                inset.left() + (width + gap) * (i % 3) as f32,
                top + (height + gap) * (i / 3) as f32,
            );
            self.key_tile(ui, *id, Rect::from_min_size(point, vec2(width, height)));
        }
    }

    fn key_tile(&mut self, ui: &mut Ui, id: u8, r: Rect) {
        let Some(k) = self.profile().keys.iter().find(|k| k.id == id) else {
            return;
        };
        let selected = self.key == id;
        let resp = ui.interact(r, ui.id().with(("pad", id)), Sense::click());
        let title = format!("K{id}: {}", k.label);
        resp.widget_info(|| {
            WidgetInfo::selected(WidgetType::Button, ui.is_enabled(), selected, &title)
        });
        let target = resp.dnd_hover_payload::<ActionKind>().is_some();
        let focused = target || resp.has_focus() || resp.hovered();
        let ink = if selected { BG } else { TEXT };
        let p = ui.painter().with_clip_rect(r.expand(7.));
        p.rect_filled(
            r.expand(2.).translate(vec2(0., 3.)),
            14,
            Color32::from_gray(10),
        );
        p.rect_filled(
            r.translate(vec2(0., 4.)),
            12,
            if selected {
                Color32::from_rgb(114, 146, 50)
            } else {
                BG
            },
        );
        p.rect(
            r,
            12,
            if selected {
                MINT
            } else if focused {
                LINE
            } else {
                Color32::from_rgb(43, 44, 52)
            },
            stroke(
                if focused { 2. } else { 1. },
                if focused {
                    TEXT
                } else if selected {
                    MINT
                } else {
                    Color32::from_rgb(84, 86, 97)
                },
            ),
            StrokeKind::Inside,
        );
        p.text(
            r.min + vec2(10., 7.),
            Align2::LEFT_TOP,
            format!("K{id}"),
            FontId::monospace(12.),
            if selected { BG } else { MUTED },
        );
        if selected {
            icon(
                ui,
                Rect::from_min_size(r.right_top() + vec2(-25., 7.), Vec2::splat(16.)),
                "circle-check",
                BG,
            );
        }
        if k.actions.len() > 1 {
            p.text(
                r.right_top() + vec2(if selected { -32. } else { -10. }, 7.),
                Align2::RIGHT_TOP,
                format!("×{}", k.actions.len()),
                FontId::monospace(12.),
                ink,
            );
        }
        let mut job = text::LayoutJob::simple(
            k.label.clone(),
            bold(if r.width() < 140. || r.height() < 90. {
                12.0
            } else {
                14.
            }),
            ink,
            r.width() - 14.,
        );
        job.wrap.max_rows = if r.height() > 82. { 2 } else { 1 };
        job.wrap.break_anywhere = true;
        let label = p.layout_job(job);
        let y = r.bottom() - label.size().y - (r.height() * 0.11).max(5.);
        let size = ((y - r.top()) * 0.41).clamp(16., 33.);
        let ic = Rect::from_center_size(
            pos2(r.center().x, (r.top() + y) * 0.5 + 5.),
            Vec2::splat(size),
        );
        icon(
            ui,
            ic,
            glyph(k),
            if selected { BG } else { key_tint(k, k.tint) },
        );
        p.galley(pos2(r.center().x - label.size().x / 2., y), label, ink);
        self.key_response(resp.on_hover_text(title), id);
    }

    fn key_response(&mut self, resp: Response, id: u8) {
        if let Some(kind) = resp.dnd_release_payload::<ActionKind>() {
            self.append_action(id, *kind);
        } else if resp.clicked() {
            self.select_key(id);
            self.compact_library = true;
        }
    }

    fn table(&mut self, ui: &mut Ui, r: Rect) {
        let width = r.width();
        let y = r.top() + 39.;
        let h = ((r.height() - 39.) / 9.).min(64.);
        let cols = [18., width * 0.20, width * 0.54, width - 48.];
        ui.painter()
            .rect_filled(Rect::from_min_size(r.min, vec2(width, 39.)), 4, LINE);
        for (x, s) in cols.iter().zip(["ID", "Ετικέτα", "Ενέργεια", "#"]) {
            ui.painter().text(
                r.min + vec2(*x, 20.),
                Align2::LEFT_CENTER,
                s,
                bold(13.),
                TEXT,
            );
        }
        for id in 1..=9 {
            let Some(k) = self.profile().keys.iter().find(|k| k.id == id) else {
                continue;
            };
            let row =
                Rect::from_min_size(pos2(r.left(), y + (id - 1) as f32 * h), vec2(width, h - 1.));
            let resp = ui.interact(row, ui.id().with(("row", id)), Sense::click());
            let selected = id == self.key;
            let info = format!("K{id}: {}", k.label);
            resp.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, selected, &info));
            let p = ui.painter();
            p.rect_filled(
                row,
                0,
                if selected {
                    SELECTED
                } else if resp.hovered()
                    || resp.has_focus()
                    || resp.dnd_hover_payload::<ActionKind>().is_some()
                {
                    CARD
                } else {
                    PANEL
                },
            );
            let c = if selected { MINT } else { TEXT };
            let start = row.left_center();
            p.text(
                start + vec2(cols[0], 0.),
                Align2::LEFT_CENTER,
                format!("K{id}"),
                bold(14.),
                c,
            );
            icon(
                ui,
                Rect::from_center_size(start + vec2(cols[1] - 23., 0.), Vec2::splat(18.)),
                glyph(k),
                key_tint(k, k.tint),
            );
            let action = match k.actions.first() {
                Some(a) => match a.kind {
                    ActionKind::Hotkey => &a.value,
                    ActionKind::DiscordMute => "Ctrl + Alt + Shift + M",
                    ActionKind::DiscordDeafen => "Ctrl + Alt + Shift + D",
                    _ => a.kind.title(),
                },
                None => "—",
            };
            for (i, s) in [(1, k.label.as_str()), (2, action)] {
                caption(
                    p,
                    Rect::from_min_max(
                        row.left_top() + vec2(cols[i], 0.),
                        row.left_bottom() + vec2(cols[i + 1] - 10., 0.),
                    ),
                    s,
                    FontId::proportional(14.),
                    c,
                );
            }
            p.text(
                start + vec2(cols[3], 0.),
                Align2::LEFT_CENTER,
                k.actions.len(),
                FontId::monospace(14.),
                c,
            );
            self.key_response(resp.on_hover_text(format!("{info} · {action}")), id);
        }
    }
}
