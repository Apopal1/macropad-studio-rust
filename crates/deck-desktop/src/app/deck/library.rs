use super::*;
use deck_domain::ActionKind::*;

const GROUPS: &[(&str, &str, &[ActionKind])] = &[
    ("Συντομεύσεις", "keyboard", &[Hotkey, Text]),
    ("Εφαρμογές", "app-window", &[Application, Url]),
    (
        "Πολυμέσα",
        "audio-lines",
        &[
            VolumeUp,
            VolumeDown,
            VolumeMute,
            PlayPause,
            NextTrack,
            PreviousTrack,
        ],
    ),
    ("Discord", "messages-square", &[DiscordMute, DiscordDeafen]),
    ("Home Assistant", "house", &[HomeAssistant]),
    ("Ακολουθίες", "layers", &[Delay, Mode, ModeNext]),
];

impl Studio {
    pub(super) fn actions_panel(&mut self, ui: &mut Ui) {
        let pane = ui.available_rect_before_wrap();
        let top = Rect::from_min_size(pane.min, vec2(pane.width(), 42.));
        section(ui, top, |ui| {
            ui.horizontal_centered(|ui| {
                let narrow = ui.available_width() < 345.;
                for (edit, label) in [
                    (false, "Ενέργειες".to_owned()),
                    (true, format!("Πλήκτρο K{}", self.key)),
                ] {
                    let selected = edit == self.compact_library;
                    let response = ui.add(
                        Button::new(
                            RichText::new(label)
                                .font(bold(if narrow { 14. } else { 17. }))
                                .color(if selected { MINT } else { MUTED }),
                        )
                        .frame(false),
                    );
                    if selected {
                        ui.painter().line_segment(
                            [response.rect.left_bottom(), response.rect.right_bottom()],
                            stroke(2., MINT),
                        );
                    }
                    if response.clicked() {
                        self.compact_library = edit;
                    }
                }
            });
        });
        let bottom = Rect::from_min_size(
            pane.left_bottom() - vec2(0., 172.),
            vec2(pane.width(), 172.),
        );
        let content = Rect::from_min_max(
            pos2(pane.left(), top.bottom() + 14.),
            bottom.right_top() - vec2(0., 10.),
        );
        section(ui, content, |ui| {
            if self.compact_library {
                self.inspector(ui);
            } else {
                self.library(ui);
            }
        });
        section(ui, bottom, |ui| {
            ui.spacing_mut().item_spacing.y = 6.;
            ui.separator();
            self.test_actions(ui);
            ui.horizontal(|ui| {
                let dirty = self.dirty();
                let (msg, color) = if dirty {
                    ("Εκκρεμούν αλλαγές", tint(3))
                } else {
                    ("Χωρίς αλλαγές", MUTED)
                };
                ui.label(RichText::new(msg).size(13.).color(color));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add_enabled(dirty, Button::new("Αναίρεση").frame(false))
                        .clicked()
                    {
                        self.revert();
                    }
                });
            });
            let w = ui.available_width();
            let dirty = self.dirty();
            if ui
                .add_enabled_ui(dirty, |ui| {
                    button_with_icon(ui, "save", "Αποθήκευση στο PC", w, true)
                })
                .inner
                .on_hover_text("Ctrl+S")
                .clicked()
            {
                self.save_current();
            }
        });
    }

    fn library(&mut self, ui: &mut Ui) {
        let selected = self
            .profile()
            .keys
            .iter()
            .find(|k| k.id == self.key)
            .and_then(|k| k.actions.first())
            .map(|a| a.kind);
        let search = ui.add(
            TextEdit::singleline(&mut self.action_search)
                .hint_text("Αναζήτηση ενέργειας")
                .margin(Margin::symmetric(13, 11))
                .desired_width(f32::INFINITY),
        );
        search
            .widget_info(|| WidgetInfo::labeled(WidgetType::TextEdit, true, "Αναζήτηση ενέργειας"));
        ui.label(
            RichText::new(format!(
                "Σύρε στο pad ή κάνε κλικ για προσθήκη στο K{}.",
                self.key
            ))
            .size(13.)
            .color(MUTED),
        );
        let query = self.action_search.trim().to_lowercase();
        let mut next = None;
        ScrollArea::vertical()
            .id_salt("library")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut found = false;
                ui.spacing_mut().item_spacing.y = 4.;
                for (index, &(name, ic, kinds)) in GROUPS.iter().enumerate() {
                    let open = self.action_category == index + 1;
                    if query.is_empty() {
                        ui.separator();
                        let (r, resp) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 40.), Sense::click());
                        resp.widget_info(|| {
                            WidgetInfo::selected(WidgetType::Button, true, open, name)
                        });
                        let color = if resp.hovered() || resp.has_focus() {
                            MINT
                        } else {
                            TEXT
                        };
                        icon(
                            ui,
                            Rect::from_center_size(
                                r.left_center() + vec2(16., 0.),
                                Vec2::splat(21.),
                            ),
                            ic,
                            tint([2, 2, 1, 1, 3, 0][index]),
                        );
                        ui.painter().text(
                            r.left_center() + vec2(47., 0.),
                            Align2::LEFT_CENTER,
                            name,
                            bold(15.),
                            color,
                        );
                        icon(
                            ui,
                            Rect::from_center_size(
                                r.right_center() - vec2(16., 0.),
                                Vec2::splat(18.),
                            ),
                            if open {
                                "chevron-down"
                            } else {
                                "chevron-right"
                            },
                            color,
                        );
                        if resp.clicked() {
                            self.action_category = if open { 0 } else { index + 1 };
                        }
                        if !open {
                            continue;
                        }
                    }
                    for &kind in kinds {
                        if !query.is_empty()
                            && !format!("{} {} {}", name, kind.title(), action_icon(kind))
                                .to_lowercase()
                                .contains(&query)
                        {
                            continue;
                        }
                        found = true;
                        let (area, resp) = ui.allocate_exact_size(
                            vec2(ui.available_width(), 38.),
                            Sense::click_and_drag(),
                        );
                        let r = Rect::from_min_max(area.min + vec2(15., 0.), area.max);
                        resp.widget_info(|| {
                            WidgetInfo::labeled(
                                WidgetType::Button,
                                true,
                                format!("Προσθήκη: {}", kind.title()),
                            )
                        });
                        resp.dnd_set_drag_payload(kind);
                        let active = selected == Some(kind);
                        let ink = if active { MINT } else { TEXT };
                        ui.painter().rect_filled(
                            r,
                            6,
                            if resp.hovered() || resp.has_focus() {
                                LINE
                            } else if active {
                                SELECTED
                            } else {
                                CARD
                            },
                        );
                        icon(
                            ui,
                            Rect::from_center_size(
                                r.left_center() + vec2(13., 0.),
                                Vec2::splat(16.),
                            ),
                            "grip-vertical",
                            MUTED,
                        );
                        icon(
                            ui,
                            Rect::from_center_size(
                                r.left_center() + vec2(42., 0.),
                                Vec2::splat(18.),
                            ),
                            action_icon(kind),
                            ink,
                        );
                        caption(
                            ui.painter(),
                            Rect::from_min_max(r.min + vec2(63., 0.), r.max - vec2(30., 0.)),
                            kind.title(),
                            bold(14.),
                            ink,
                        );
                        icon(
                            ui,
                            Rect::from_center_size(
                                r.right_center() - vec2(16., 0.),
                                Vec2::splat(17.),
                            ),
                            "plus",
                            ink,
                        );
                        if resp.dragged() {
                            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                            if let Some(pos) = resp.interact_pointer_pos() {
                                let p = ui
                                    .ctx()
                                    .layer_painter(LayerId::new(Order::Tooltip, resp.id));
                                p.text(
                                    pos + vec2(10., 10.),
                                    Align2::LEFT_TOP,
                                    kind.title(),
                                    bold(15.),
                                    MINT,
                                );
                            }
                        }
                        if resp.clicked() {
                            next = Some(kind);
                        }
                    }
                }
                if !found && !query.is_empty() {
                    muted(ui, "Δεν βρέθηκε ενέργεια.");
                }
                ui.separator();
                if let Some(key) = self.profile().keys.iter().find(|k| k.id == self.key) {
                    let label = format!("K{}    {}", self.key, key.label);
                    if button_with_icon(ui, "pencil", &label, ui.available_width(), false).clicked()
                    {
                        self.compact_library = true;
                    }
                }
            });
        if let Some(kind) = next {
            self.append_action(self.key, kind);
        }
    }

    pub(super) fn append_action(&mut self, id: u8, kind: ActionKind) {
        self.select_key(id);
        if kind == HomeAssistant {
            self.page = Page::Home;
            return;
        }
        let mut action = kind.default_action();
        if kind == Mode {
            action.value = self.draft.profiles[0].id.clone();
        }
        if let Some(key) = self.draft.profiles[self.profile]
            .keys
            .iter_mut()
            .find(|k| k.id == id)
        {
            if key.actions.len() >= 12 {
                self.notice = Some((format!("Το K{id} έχει ήδη 12 βήματα."), true));
                return;
            }
            if key.actions.is_empty() && (key.label.is_empty() || key.label == "Χωρίς ενέργεια")
            {
                key.label = kind.title().into();
            }
            key.actions.push(action);
            self.compact_library = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dropping_actions_keeps_existing_chain_and_saved_snapshot() {
        let (_ctx, mut app, _tmp) = super::super::super::headless::ready();
        app.append_action(1, Delay);
        let steps = &app
            .profile()
            .keys
            .iter()
            .find(|k| k.id == 1)
            .unwrap()
            .actions;
        assert_eq!(steps[0].kind, DiscordMute);
        assert_eq!(steps[1].kind, Delay);
        assert!(app.dirty());
        for _ in 0..15 {
            app.append_action(1, Delay);
        }
        assert_eq!(app.profile().keys[0].actions.len(), 12);
        assert_eq!(app.saved.profiles[0].keys[0].actions.len(), 1);
        app.append_action(2, HomeAssistant);
        assert!(app.page == Page::Home);
        assert_eq!(app.key, 2);
        assert_eq!(app.profile().keys[1].actions.len(), 1);
    }

    /// Exercise egui's actual drag lifecycle so a layout change cannot silently swallow drops.
    #[test]
    fn drag_discord_from_library_to_another_key() {
        use eframe::egui::Event as Input;
        let (ctx, mut app, _dir) = super::super::super::headless::ready();
        let mut draw = |events| {
            ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440., 960.))),
                    events,
                    ..Default::default()
                },
                |ctx| app.render(ctx),
            )
        };
        for _ in 0..3 {
            let _ = draw(vec![]);
        }
        let frame = draw(vec![]);
        let point = |label: &str, left: f32| {
            frame
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    epaint::Shape::Text(t) if t.galley.text() == label && t.pos.x > left => {
                        Some(t.pos + t.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .expect("visible key or action")
        };
        let from = point("Discord mute", 910.);
        let to = point("K8", 0.);
        let button = |pos, pressed| Input::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let _ = draw(vec![Input::PointerMoved(from), button(from, true)]);
        let _ = draw(vec![Input::PointerMoved(from - vec2(20., 0.))]);
        let _ = draw(vec![Input::PointerMoved(to)]);
        let _ = draw(vec![button(to, false)]);
        assert_eq!(app.key, 8);
        let actions = &app.profile().keys[7].actions;
        assert_eq!(actions.len(), 2);
        assert_eq!(actions[0].value, "Ctrl+V");
        assert_eq!(actions[1].kind, DiscordMute);
    }
}
