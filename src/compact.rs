//! Touch-first editor. Keep the full command ribbon available for specialist tools.
use super::*;
const BLUE: Color32 = Color32::from_rgb(10, 104, 245);
pub(super) fn set_classic(ctx: &Context, value: bool) {
    ctx.data_mut(|d| d.insert_temp(Id::new("classic ribbon"), value));
}
pub fn classic(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp(Id::new("classic ribbon")).unwrap_or(false))
}
impl App {
    fn inspector(&mut self, docks: bool, s: Sheet) {
        if docks {
            self.side = true;
            if s == Sheet::Explorer {
                self.panels.explorer_hidden = false
            } else {
                self.panels.props_hidden = false
            }
        } else {
            self.sheet = if self.sheet == Some(s) { None } else { Some(s) };
        }
    }
    fn quick_tools(&mut self, ui: &mut Ui, docks: bool, act: &mut Option<C>) {
        ui.spacing_mut().interact_size = vec2(130., 31.);
        ui.menu_button("Studio",|ui|{
            for (c,title) in [(C::Showcase,"Showcase 360°"),(C::CodePad,"Script editor"),(C::LayoutPick,"Switch workspace")]{
                if ui.button(title).clicked(){*act=Some(c);ui.close_menu();}
            }
        });
        ui.menu_button("Project", |ui| self.menu_items(ui, "File", act));
        if ui.button("Auto-rig").clicked() {
            *act=Some(C::AutoRig);
            ui.close_menu();
        }
        ui.menu_button("Transform", |ui| {
            for (c, label) in [
                (C::Move, "Move"),
                (C::Rotate, "Rotate"),
                (C::Scale, "Scale"),
                (C::Tab, "Edit mesh"),
                (C::FrameSel, "Focus"),
            ] {
                if ui.button(label).clicked() {
                    *act = Some(c);
                    ui.close_menu();
                }
            }
        });
        ui.menu_button("Workspace", |ui| {
            for (title, s) in [("Explorer", Sheet::Explorer), ("Properties", Sheet::Props)] {
                if ui.button(title).clicked() {
                    self.inspector(docks, s);
                    ui.close_menu();
                }
            }
            if docks && ui.button("Toggle sidebar").clicked() {
                *act = Some(C::Panel);
                ui.close_menu()
            }
            if ui.button("Full screen").clicked() {
                self.fullscreen = true;
                ui.close_menu()
            }
            if ui.button("Full ribbon").clicked() {
                set_classic(ui.ctx(), true);
                ui.close_menu()
            }
            for (c, label) in [
                (C::Lighting, "Lighting"),
                (C::Music, "Music"),
                (C::UvWin, "UV editor"),
                (C::Search, "Find command"),
            ] {
                if ui.button(label).clicked() {
                    *act = Some(c);
                    ui.close_menu()
                }
            }
            if ui.button("Donate").clicked() {
                self.donations.open = true;
                ui.close_menu()
            }
        });
        if ui.button("AI connections").clicked() {
            *act = Some(C::Link);
            ui.close_menu()
        }
        if ui.button("IMO Studio").clicked() {
            self.imo.open = true;
            ui.close_menu()
        }
        if ui.button("Cutscenes").clicked() {
            self.pick_compact(3, docks, act);
            self.scenes_open = true;
            ui.close_menu();
        }
        if ui
            .button(if self.set.mute {
                "Enable sound"
            } else {
                "Mute sound"
            })
            .clicked()
        {
            *act = Some(C::Sound);
            ui.close_menu()
        }
        if ui.button("Save").clicked() {
            *act = Some(C::Save);
            ui.close_menu()
        }
    }
    fn pick_compact(&mut self, i: usize, docks: bool, act: &mut Option<C>) {
        self.fx = Some(Fx::Toggle);
        match i {
            0 => {
                self.panels.tab = panels::Tab::Object;
                *act = Some(C::ObjMode);
            }
            1 => {
                self.ed.leave_anim();
                self.ed.leave_vfx();
                *act = Some(C::Sculpt);
                self.inspector(docks, Sheet::Props);
            }
            2 => {
                self.ed.leave_anim();
                self.ed.leave_vfx();
                self.ed.set_mode(Mode::Object);
                self.panels.tab = panels::Tab::Mat;
                self.inspector(docks, Sheet::Props);
            }
            3 => {
                if self.ed.anim {
                    self.scenes_open = !self.scenes_open
                } else {
                    self.ed.leave_vfx();
                    self.ed.enter_anim();
                }
                self.sheet = None;
            }
            _ => *act = Some(C::Export),
        }
    }
    pub fn compact_header(&mut self, ctx: &Context, docks: bool, act: &mut Option<C>) {
        let w = ctx.screen_rect().width();
        let h = if ctx.screen_rect().height() < 480. {
            43.
        } else {
            56.
        };
        TopBottomPanel::top("studio")
            .exact_height(h)
            .frame(
                egui::Frame::new()
                    .fill(BG)
                    .inner_margin(Margin::symmetric(5, 0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.;
                    ui.spacing_mut().button_padding = vec2(5., 4.);
                    ui.spacing_mut().interact_size = vec2(24., 30.);
                    let (b, q) = ui.allocate_exact_size(Vec2::splat(32.), Sense::click());
                    screens::logo(ui.painter(), self.logo.id(), b, 1., 0., TEXT);
                    if q.on_hover_text("Home").clicked() {
                        *act = Some(C::Menu)
                    }
                    if w >= 575. {
                        let name = self
                            .ed
                            .path
                            .as_ref()
                            .and_then(|p| p.file_stem())
                            .and_then(|x| x.to_str())
                            .unwrap_or("Untitled");
                        let label = format!(
                            "{}{}  {}",
                            if self.ed.dirty { "* " } else { "" },
                            name.chars()
                                .take(if w < 900. { 8 } else { 16 })
                                .collect::<String>(),
                            ph::CARET_DOWN
                        );
                        ui.menu_button(label, |ui| self.menu_items(ui, "File", act));
                    }
                    let active = if self.ed.anim {
                        3
                    } else if self.ed.mode == Mode::Sculpt {
                        1
                    } else if self.panels.tab == panels::Tab::Mat {
                        2
                    } else {
                        0
                    };
                    let text = w >= 720.;
                    let spare = if w >= 900. {
                        156.
                    } else if w >= 575. {
                        112.
                    } else if w >= 365. {
                        109.
                    } else {
                        39.
                    };
                    let bw = ((ui.available_width() - spare - 22.) / 5.).clamp(28., 116.);
                    ui.add_space(((ui.available_width() - spare - 22. - bw * 5.) * 0.5).max(0.));
                    for (i, (g, label)) in [
                        (ph::CUBE, "Model"),
                        (ph::PAINT_BRUSH, "Sculpt"),
                        (ph::PALETTE, "Materials"),
                        (ph::PLAY, "Animate"),
                        (ph::EXPORT, "Export"),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let label = if i == 3 && self.ed.anim {
                            "Scenes"
                        } else {
                            label
                        };
                        let (r, res) = ui.allocate_exact_size(vec2(bw, h - 12.), Sense::click());
                        ui.painter().rect_filled(
                            r,
                            7.,
                            if i == active {
                                BLUE
                            } else if res.hovered() {
                                RAISED
                            } else {
                                PANEL
                            },
                        );
                        let title = if text {
                            format!("{g}  {label}")
                        } else {
                            g.to_owned()
                        };
                        let sz = if text { (bw / 7.).clamp(10., 14.) } else { 18. };
                        ui.painter()
                            .text(r.center(), Align2::CENTER_CENTER, title, font(sz), TEXT);
                        if res.on_hover_text(label).clicked() {
                            self.pick_compact(i, docks, act)
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.menu_button("•••", |ui| self.quick_tools(ui, docks, act));
                        if w >= 365. {
                            for (g, c, name) in [
                                (ph::ARROW_U_UP_RIGHT, C::Redo, "Redo"),
                                (ph::ARROW_U_UP_LEFT, C::Undo, "Undo"),
                            ] {
                                if icon(ui, g, false, 31., name).clicked() {
                                    *act = Some(c)
                                }
                            }
                        }
                        if w >= 900.
                            && icon(ui, ph::SPEAKER_HIGH, !self.set.mute, 32., "Sound").clicked()
                        {
                            *act = Some(C::Sound)
                        }
                    });
                })
            });
    }
    pub fn compact_sides(&mut self, ctx: &Context, docks: bool, act: &mut Option<C>) {
        let small = ctx.screen_rect().width() < 800.;
        let width = if small { 50. } else { 73. };
        let frame = egui::Frame::new().fill(PANEL).inner_margin(5);
        SidePanel::left("tool strip")
            .exact_width(width + 10.)
            .resizable(false)
            .frame(frame)
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 4.;
                ScrollArea::vertical()
                    .scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(ui, |ui| {
                        let h = ((ui.available_height() - 21.) / 5.).clamp(36., 70.);
                        for (g, l, c) in [
                            (ph::CURSOR, "Select", C::ObjMode),
                            (ph::PLUS, "Add", C::AddMenu),
                            (ph::COPY, "Duplicate", C::Dup),
                            (ph::TRASH, "Delete", C::Delete),
                        ] {
                            let (r, q) = ui.allocate_exact_size(vec2(width, h), Sense::click());
                            let on = c == C::ObjMode
                                && self.ed.mode == Mode::Object
                                && self.ed.modal.is_none();
                            if on || q.hovered() {
                                ui.painter().rect_filled(
                                    r,
                                    7.,
                                    if on {
                                        Color32::from_rgb(16, 34, 64)
                                    } else {
                                        RAISED
                                    },
                                );
                            }
                            if on {
                                ui.painter().rect_stroke(
                                    r,
                                    7.,
                                    Stroke::new(2., BLUE),
                                    StrokeKind::Inside,
                                );
                            }
                            let labels = h >= 43.;
                            glyph(
                                ui.painter(),
                                r.center() - vec2(0., if labels { 8. } else { 0. }),
                                g,
                                21.,
                                TEXT,
                            );
                            if labels {
                                ui.painter().text(
                                    r.center_bottom() - vec2(0., 4.),
                                    Align2::CENTER_BOTTOM,
                                    l,
                                    font(if small { 9. } else { 12. }),
                                    TEXT,
                                );
                            }
                            if q.on_hover_text(l).clicked() {
                                if c == C::ObjMode && self.ed.modal.is_some() {
                                    self.ed.cancel()
                                } else if c == C::ObjMode && self.ed.anim {
                                    self.ed.play = false
                                } else {
                                    *act = Some(c)
                                }
                            }
                        }
                        ui.spacing_mut().interact_size = vec2(width, h);
                        ui.menu_button("More", |ui| self.quick_tools(ui, docks, act));
                    });
            });
        if !docks || !self.side {
            return;
        }
        self.panels.split = true;
        let w = (ctx.screen_rect().width() * 0.21).clamp(204., 320.);
        SidePanel::right("Inspector")
            .default_width(w)
            .width_range(185.0..=365.)
            .frame(frame)
            .show(ctx, |ui| {
                let h = ui.available_height();
                if self.panels.explorer_hidden {
                    if ui
                        .button(format!("{}  Explorer", ph::FOLDER_OPEN))
                        .clicked()
                    {
                        self.panels.explorer_hidden = false;
                    }
                } else {
                    let top = if self.panels.props_hidden {
                        (h - 40.).max(52.)
                    } else {
                        h * 0.39
                    };
                    ui.allocate_ui_with_layout(
                        vec2(ui.available_width(), top),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_clip_rect(ui.max_rect().intersect(ui.clip_rect()));
                            self.panels.explorer(ui, &mut self.ed);
                        },
                    );
                }
                ui.separator();
                if self.panels.props_hidden {
                    if ui
                        .button(format!("{}  Properties", ph::SLIDERS_HORIZONTAL))
                        .clicked()
                    {
                        self.panels.props_hidden = false;
                    }
                } else if let Some(c) = self.panels.show(ui, &mut self.ed, false) {
                    *act = Some(c)
                }
            });
    }
    pub fn classic_switch(ui: &mut Ui) {
        if ui
            .button("Simple")
            .on_hover_text("Compact editor")
            .clicked()
        {
            set_classic(ui.ctx(), false)
        }
    }
}

#[test]
fn studio_small_layouts() {
    let ctx = Context::default();
    let mut app = App::new(&ctx, vec![], true);
    for (w, h) in [(320., 620.), (640., 320.), (820., 390.), (1536., 694.)] {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, h))),
            ..Default::default()
        };
        let _ = ctx.run(input.clone(), |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                screens::menu(ui, app.logo.id(), 0., &[], &mut app.cards, &app.rd);
            });
        });
        let _ = ctx.run(input, |ctx| app.editor(ctx, 1.));
        assert!(
            app.view_rect.width() > w * 0.4 && app.view_rect.height() > h * 0.5,
            "{w} × {h} {:?}",
            app.view_rect
        );
    }
}
