use super::*;
use crate::icons::icon;

const TABS: [(Page, &str, &str); 5] = [
    (Page::Deck, "layout-grid", "Πλήκτρα"),
    (Page::Display, "monitor", "Οθόνη OLED"),
    (Page::Home, "house", "Home Assistant"),
    (Page::Activity, "activity", "Δραστηριότητα"),
    (Page::Settings, "settings", "Ρυθμίσεις"),
];

fn nav_item(
    ui: &mut Ui,
    width: f32,
    height: f32,
    label: &str,
    glyph: &str,
    active: bool,
    icons_only: bool,
) -> Response {
    let response = ui.add_sized([width, height], Button::new("").frame(false));
    response.widget_info(|| {
        WidgetInfo::selected(WidgetType::SelectableLabel, ui.is_enabled(), active, label)
    });
    let rect = response.rect;
    let color = if active {
        MINT
    } else if response.hovered() || response.has_focus() {
        TEXT
    } else {
        MUTED
    };
    if active {
        ui.painter().line_segment(
            [
                rect.left_bottom() - vec2(-7., 1.5),
                rect.right_bottom() - vec2(7., 1.5),
            ],
            stroke(2.5, MINT),
        );
    }
    let text = ui.painter().layout_no_wrap(label.into(), bold(14.), color);
    let dx = if icons_only {
        0.
    } else {
        (text.size().x + 9.) / 2.
    };
    let center = rect.center() - vec2(dx, 0.);
    icon(
        ui,
        Rect::from_center_size(center, Vec2::splat(18.)),
        glyph,
        color,
    );
    if !icons_only {
        ui.painter()
            .galley(center + vec2(18., -text.size().y / 2.), text, color);
    }
    response.on_hover_text(label)
}

impl Studio {
    pub(super) fn navigation(&mut self, ctx: &Context) {
        let compact = ctx.content_rect().width() < 1160. || ctx.content_rect().height() < 780.;
        let height = if compact { 54. } else { 66. };
        TopBottomPanel::top("navigation")
            .exact_height(height)
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(PANEL)
                    .inner_margin(Margin::symmetric(if compact { 14 } else { 24 }, 0)),
            )
            .show(ctx, |ui| {
                ui.set_height(height);
                ui.horizontal_centered(|ui| {
                    let width = ui.available_width();
                    let icons_only = width < 1000.;
                    let (logo, _) = ui.allocate_exact_size(Vec2::splat(25.), Sense::hover());
                    for y in 0..3 {
                        for x in 0..3 {
                            let min = logo.min + vec2(9. * x as f32, 9. * y as f32);
                            ui.painter().rect_filled(
                                Rect::from_min_size(min, Vec2::splat(6.6)),
                                2,
                                if x == 0 && y == 2 { TEXT } else { MINT },
                            );
                        }
                    }
                    if width >= 650. {
                        ui.label(RichText::new("Control Deck").font(bold(17.)));
                    }
                    let gap = ((width - 1020.) / 2.).clamp(0., 110.);
                    ui.add_space(gap);
                    ui.spacing_mut().item_spacing.x = if compact { 3. } else { 8. };
                    for (page, glyph, label) in TABS {
                        let w = if icons_only {
                            (width * 0.095).clamp(34., 68.)
                        } else {
                            ui.painter()
                                .layout_no_wrap(label.into(), bold(14.), TEXT)
                                .size()
                                .x
                                + if compact { 40. } else { 50. }
                        };
                        let response =
                            nav_item(ui, w, height, label, glyph, self.page == page, icons_only);
                        if response.clicked() {
                            self.page = page;
                        }
                        if (page == Page::Deck && self.dirty())
                            || (page == Page::Display && self.art_dirty())
                        {
                            ui.painter().circle_filled(
                                response.rect.right_top() + vec2(-6., 11.),
                                3.,
                                tint(3),
                            );
                        }
                    }
                    let (msg, color) = if self.status.demo {
                        ("Προσομοίωση", MUTED)
                    } else if self.status.usb_connected && self.status.usb_synced {
                        ("USB σε σύνδεση", MINT)
                    } else if self.status.usb_connected {
                        ("USB σε αναμονή", tint(3))
                    } else {
                        ("USB εκτός σύνδεσης", tint(3))
                    };
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                Button::new(
                                    RichText::new(format!("●  {msg}")).size(13.).color(color),
                                )
                                .frame(false)
                                .truncate(),
                            )
                            .on_hover_text(&self.status.usb_message)
                            .clicked()
                        {
                            self.page = Page::Settings;
                        }
                    });
                });
            });
    }
    pub(super) fn footer(&mut self, ctx: &Context) {
        let compact = ctx.content_rect().width() < 1160. || ctx.content_rect().height() < 780.;
        let height = if compact { 42. } else { 46. };
        TopBottomPanel::bottom("status")
            .exact_height(height)
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(PANEL)
                    .inner_margin(Margin::symmetric(if compact { 12 } else { 20 }, 0)),
            )
            .show(ctx, |ui| {
                ui.set_height(height);
                ui.horizontal_centered(|ui| {
                    let narrow = ui.available_width() < 910.;
                    let (glyph, label) = if self.status.paused {
                        ("play", "Συνέχιση macros")
                    } else {
                        ("pause", "Παύση macros")
                    };
                    if ui
                        .add_enabled_ui(self.ready, |ui| {
                            nav_item(ui, 158., height - 4., label, glyph, false, narrow)
                        })
                        .inner
                        .clicked()
                    {
                        self.send(Command::Pause(!self.status.paused));
                    }
                    if let Some(deadline) = self.status.test_deadline {
                        let remaining = deadline.saturating_duration_since(Instant::now());
                        ui.colored_label(
                            tint(3),
                            if remaining.is_zero() {
                                "Δοκιμή σε εξέλιξη".into()
                            } else {
                                format!("Δοκιμή σε {:.1} s", remaining.as_secs_f32())
                            },
                        );
                        if ui.button("Ακύρωση").clicked() {
                            self.send(Command::CancelTest);
                        }
                        if !remaining.is_zero() {
                            ctx.request_repaint_after(Duration::from_millis(100));
                        }
                        return;
                    }
                    if self.status.io_busy || self.status.running_jobs > 0 {
                        ui.spinner();
                    }
                    let deck = self.page == Page::Deck;
                    let oled = self.page == Page::Display;
                    let space = if deck { 180. } else { 330. };
                    let width = (ui.available_width() - space).max(10.);
                    ui.allocate_ui_with_layout(
                        vec2(width, height - 4.),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            if let Some((msg, error)) = &self.notice {
                                let msg = msg.clone();
                                let error = *error;
                                if ui
                                    .small_button("×")
                                    .on_hover_text("Κλείσιμο μηνύματος")
                                    .clicked()
                                {
                                    self.notice = None;
                                }
                                ui.add(
                                    Label::new(RichText::new(&msg).size(13.).color(if error {
                                        RED
                                    } else {
                                        MINT
                                    }))
                                    .truncate(),
                                )
                                .on_hover_text(msg);
                            } else {
                                let active = &self.saved.active().name;
                                let summary = if self.status.demo {
                                    format!("Είσοδοι ανενεργές   /   PC: {active}")
                                } else if let Some(mode) = self.status.pad_mode {
                                    format!(
                                        "PC: {active}   /   Pad: {:02}   /   Είσοδοι: {} από 72",
                                        u16::from(mode) + 1,
                                        self.status.input.registered
                                    )
                                } else {
                                    format!(
                                        "PC: {active}   /   Είσοδοι: {} από 72",
                                        self.status.input.registered
                                    )
                                };
                                ui.add(
                                    Label::new(RichText::new(&summary).color(MUTED).size(13.))
                                        .truncate(),
                                )
                                .on_hover_text(summary);
                            }
                        },
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if deck {
                            if nav_item(
                                ui,
                                168.,
                                height - 4.,
                                &format!("Γραφικό K{}", self.key),
                                "monitor",
                                self.art_dirty(),
                                false,
                            )
                            .clicked()
                            {
                                self.page = Page::Display;
                            }
                        } else {
                            let dirty = if oled { self.art_dirty() } else { self.dirty() };
                            let text = if oled {
                                "Αποθήκευση OLED στο PC"
                            } else {
                                "Αποθήκευση πλήκτρων"
                            };
                            if primary(ui, text, self.ready && dirty)
                                .on_hover_text("Ctrl+S")
                                .clicked()
                            {
                                self.save_current();
                            }
                            if ui.add_enabled(dirty, Button::new("Αναίρεση")).clicked() {
                                self.revert();
                            }
                        }
                    });
                });
            });
    }
}
