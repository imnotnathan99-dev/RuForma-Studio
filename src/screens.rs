//! RuForma main menu.
use crate::theme::*;
use egui::*;

pub fn logo(p: &Painter, tex: TextureId, r: Rect, _reveal: f32, _time: f32, _tint: Color32) {
    p.image(
        tex,
        r,
        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
        Color32::WHITE,
    );
}

#[derive(Clone, PartialEq, Debug)]
pub enum MenuAct {
    New(Start, crate::scene::Language),
    Open,
    Import,
    Recent(String),
    Changed(String,Option<std::path::PathBuf>),
    Donate,
    Settings,
    Link,
    About,
    Update,
    Quit,
}
#[derive(Clone, Copy, PartialEq, Debug)]
#[allow(dead_code)]
pub enum Start {
    Cube,
    Empty,
    Sculpt,
    Dummy,
    R6,
    R15,
}

#[derive(Default)]
pub struct Starters {
    edit:Option<(String,String,bool,String)>,
    pub plain: bool,
    pub choosing: Option<Start>,
    images: std::collections::HashMap<String, Option<TextureHandle>>,
    pending: Option<std::sync::mpsc::Receiver<(String, Option<ColorImage>)>>,
    art: Option<TextureHandle>,
}
impl Starters {
    pub fn clear(&mut self) {
        self.edit=None;
        self.choosing = None;
        self.art = None;
        self.images.clear();
        self.pending = None;
    }
    fn thumbnail(&mut self, ctx: &Context, path: &str) -> Option<TextureId> {
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok((name, picture)) => {
                    self.images.insert(
                        name,
                        picture.map(|img| ctx.load_texture("project", img, TextureOptions::LINEAR)),
                    );
                    self.pending = None;
                    ctx.request_repaint();
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.pending = None,
                _ => {}
            }
        }
        if self.pending.is_none() && !self.images.contains_key(path) {
            let (tx, rx) = std::sync::mpsc::channel();
            self.pending = Some(rx);
            let f = path.to_owned();
            let wake = ctx.clone();
            self.images.insert(f.clone(), None);
            let _ = std::thread::Builder::new()
                .stack_size(12 << 20)
                .name("project-preview".into())
                .spawn(move || {
                    let picture = std::panic::catch_unwind(|| {
                        static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());
                        let _lock = SERIAL.lock().ok()?;
                        if std::fs::metadata(&f).ok()?.len() > 24 * 1024 * 1024 {
                            return None;
                        }
                        let scene = crate::scene::Scene::load(std::path::Path::new(&f)).ok()?;
                        if scene
                            .objects
                            .iter()
                            .map(|o| o.mesh.faces.len())
                            .sum::<usize>()
                            > 300_000
                        {
                            return None;
                        }
                        let mut e = crate::editor::Editor::new(scene);
                        e.grid = false;
                        e.sel.clear();
                        e.cam.view(-1.05, 0.38);
                        e.frame_all();
                        for _ in 0..100 {
                            if !e.cam.tick(0.05) {
                                break;
                            }
                        }
                        let mut frame = e.frame();
                        frame.outline = false;
                        Some(crate::soft::picture_at(&frame, 224, 140, false))
                    })
                    .ok()
                    .flatten();
                    let _ = tx.send((f, picture));
                    wake.request_repaint();
                });
        }
        self.images.get(path)?.as_ref().map(|t| t.id())
    }
}

pub fn menu(
    ui: &mut Ui,
    tex: TextureId,
    t: f32,
    recent: &[String],
    cards: &mut Starters,
    _rd: &Option<std::sync::Arc<std::sync::Mutex<crate::render::Renderer>>>,
) -> Option<MenuAct> {
    let r = ui.max_rect();
    let mut out = None;
    if let Some((path,name,confirm,error))=&mut cards.edit {
        let mut close=false;
        egui::Modal::new(Id::new("project actions")).show(ui.ctx(),|ui|{
            ui.set_width((r.width()-68.).clamp(150.,320.));
            let old=std::path::Path::new(path);
            ui.heading("Manage project");
            ui.label(old.display().to_string());
            if *confirm {
                ui.label("Permanently delete this project file?");
                if ui.button("Delete permanently").clicked(){
                    match std::fs::remove_file(old){
                        Ok(())=>{out=Some(MenuAct::Changed(path.clone(),None));close=true;}
                        Err(e)=>*error=e.to_string(),
                    }
                }
            }else{
                ui.text_edit_singleline(name);
                ui.horizontal_wrapped(|ui|{
                    if ui.button("Rename").clicked(){
                        match rename_project(old,name){
                            Ok(p)=>{out=Some(MenuAct::Changed(path.clone(),Some(p)));close=true;}
                            Err(e)=>*error=e,
                        }
                    }
                    if ui.button("Delete…").clicked(){*confirm=true;}
                });
            }
            if !error.is_empty(){ui.label(error.as_str());}
            if ui.button("Cancel").clicked(){close=true;}
        });
        if close {cards.edit=None;}
        return out;
    }
    let vertical = r.width() < r.height() * 0.92;
    let margin = (r.height() * 0.044).clamp(8., 32.);
    let w = if vertical {
        r.width() - 2. * margin
    } else {
        (r.width() * 0.35).clamp(272., 448.).min(r.width() * 0.62)
    };
    let split = (r.width() * 0.5625).min(r.height() * 0.44);
    let art = if vertical {
        Rect::from_min_size(r.min, vec2(r.width(), split + margin))
    } else {
        r
    };
    let tex_art = cards.art.get_or_insert_with(|| {
        let im = image::load_from_memory(include_bytes!("../assets/dawn.webp"))
            .expect("bundled background")
            .to_rgba8();
        ui.ctx().load_texture(
            "Dawn",
            ColorImage::from_rgba_unmultiplied([im.width() as usize, im.height() as usize], &im),
            TextureOptions::LINEAR,
        )
    });
    let aspect = art.aspect_ratio() / (16. / 9.);
    let dx = aspect.min(1.);
    let dy = aspect.recip().min(1.);
    let y = (1. - dy) * 0.56;
    let uv = Rect::from_min_size(pos2(0., y), vec2(dx, dy));
    let p = ui.painter();
    p.rect_filled(r, 0., BG);
    p.image(tex_art.id(), art, uv, Color32::WHITE);
    let card = Rect::from_min_max(
        pos2(
            r.right() - w - margin,
            if vertical {
                r.top() + split - margin
            } else {
                r.top() + margin
            },
        ),
        r.max - Vec2::splat(margin),
    );
    let alpha = (t / 0.38).clamp(0., 1.);
    if alpha < 1. { ui.ctx().request_repaint(); }
    // Fade from the artwork into the controls. Keep the text on the opaque side.
    let mut shade = egui::Mesh::default();
    let edge = if vertical { card.top() } else { card.left() };
    let depth = if vertical { 72. } else { 124. };
    for (at, opacity) in [(edge-depth,0.), (edge-depth*0.45,78.), (edge,218.),
                           (if vertical { r.bottom() } else { r.right() },248.)] {
        let tint = Color32::from_black_alpha((opacity*alpha) as u8);
        shade.colored_vertex(if vertical {pos2(r.left(),at)} else {pos2(at,r.top())},tint);
        shade.colored_vertex(if vertical {pos2(r.right(),at)} else {pos2(at,r.bottom())},tint);
    }
    for i in [0,2,4] {
        shade.add_triangle(i,i+1,i+2);
        shade.add_triangle(i+1,i+3,i+2);
    }
    p.add(Shape::mesh(shade));
    let short = card.height() < 410.;
    let pad = if short { 12. } else { 19. };
    let inner = card.shrink(pad);
    ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| {
        ui.set_clip_rect(inner);
        ui.set_opacity(alpha);
        ui.spacing_mut().item_spacing = vec2(6., if short { 5. } else { 9. });
        ui.horizontal(|ui| {
            let d = if short { 33. } else { 46. };
            let (b, _) = ui.allocate_exact_size(Vec2::splat(d), Sense::hover());
            logo(ui.painter(), tex, b, 1., 0., TEXT);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.;
                ui.label(RichText::new("RuForma Studio").font(bold(if w < 300. {
                    16.
                } else {
                    20.
                })));
                ui.label(
                    RichText::new(concat!("VERSION  ", env!("CARGO_PKG_VERSION")))
                        .font(font(10.))
                        .color(DIM),
                );
            });
        });
        ui.hyperlink_to(RichText::new("Join IMO on Discord ↗").font(font(12.)).color(Color32::from_rgb(168,181,255)), "https://discord.gg/RjJZKQFVKd");
        ui.separator();
        ScrollArea::vertical()
            .id_salt("project hub")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let height = if short { 34. } else { 42. };
                let col = (ui.available_width() - 6.) * 0.5;
                let button = |ui: &mut Ui, text: &str, primary: bool| {
                    ui.add_sized(
                        [col, height],
                        Button::new(
                            RichText::new(text)
                                .font(font(if col < 117. { 11. } else { 13. }))
                                .color(if primary { BG } else { TEXT }),
                        )
                        .fill(if primary { TEXT } else { PANEL })
                        .corner_radius(7.),
                    )
                    .clicked()
                };
                ui.horizontal(|ui| {
                    if button(ui, "Create project", true) {
                        cards.choosing = Some(Start::Empty)
                    }
                    if button(ui, "Open project", false) {
                        out = Some(MenuAct::Open)
                    }
                });
                ui.horizontal(|ui| {
                    if button(ui, "Import model", false) {
                        out = Some(MenuAct::Import)
                    }
                    if button(ui, "Connect AI", false) {
                        out = Some(MenuAct::Link)
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Stage").color(DIM));
                    ui.selectable_value(&mut cards.plain, false, "Outdoor");
                    ui.selectable_value(&mut cards.plain, true, "Studio");
                });
                ui.label(RichText::new("Start with a template").font(bold(14.)));
                for pair in [
                    [("Dummy", Start::Dummy), ("Cube", Start::Cube)],
                    [("R6 rig", Start::R6), ("R15 rig", Start::R15)],
                    [("Sculpt", Start::Sculpt), ("Baseplate", Start::Empty)],
                ] {
                    ui.horizontal(|ui| {
                        for (name, st) in pair {
                            if button(ui, name, false) {
                                cards.choosing = Some(st)
                            }
                        }
                    });
                }
                if !recent.is_empty() {
                    ui.separator();
                    ui.label(RichText::new("Recent projects").font(bold(14.)));
                }
                for f in recent {
                    ui.horizontal(|ui| {
                        if let Some(id) = cards.thumbnail(ui.ctx(), f) {
                            ui.image((id, vec2(42., 31.)));
                        }
                        let name = std::path::Path::new(f)
                            .file_stem()
                            .unwrap_or_default()
                            .to_string_lossy();
                        if ui
                            .add_sized(
                                [(ui.available_width()-52.).max(36.), 38.],
                                Button::new(name.as_ref()).truncate(),
                            )
                            .clicked()
                        {
                            out = Some(MenuAct::Recent(f.clone()));
                        }
                        if ui.add_sized([42.,38.],Button::new("•••")).clicked(){
                            cards.edit=Some((f.clone(),name.to_string(),false,String::new()));
                        }
                    });
                }
                ui.separator();
                for pair in [
                    [("Donate", MenuAct::Donate), ("Settings", MenuAct::Settings)],
                    [("Updates", MenuAct::Update), ("About", MenuAct::About)],
                ] {
                    ui.horizontal(|ui| {
                        for (name, a) in pair {
                            if button(ui, name, false) {
                                out = Some(a)
                            }
                        }
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    ui.hyperlink_to(
                        "IMO Studio",
                        "https://github.com/imnotnathan99-dev/IMO-Studio",
                    );

                    if ui.button("Quit").clicked() {
                        out = Some(MenuAct::Quit)
                    }
                });
            });
    });
    if let Some(st) = cards.choosing {
        use crate::scene::Language;
        let mut cancel = false;
        let response = egui::Modal::new(Id::new("project-language")).show(ui.ctx(), |ui| {
            let w = (ui.ctx().screen_rect().width() - 52.).clamp(210., 480.);
            ui.set_width(w);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(match st {
                        Start::R6 => "R6 · Noob",
                        Start::R15 => "R15 · Dummy",
                        _ => "New project",
                    })
                    .font(bold(18.))
                    .color(TEXT),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    cancel = ui.button("Cancel").clicked();
                });
            });
            ui.label("Choose a scripting language for AI builds");
            ui.add_space(5.);
            ui.spacing_mut().item_spacing = vec2(6., 6.);
            let options: [(&str, Option<Language>, &[u8]); 4] = [
                (
                    "Python",
                    Some(Language::Python),
                    include_bytes!("../assets/ui/python.jpg"),
                ),
                ("Rhai", Some(Language::Rhai), &[]),
                (
                    "C++",
                    Some(Language::Cpp),
                    include_bytes!("../assets/ui/cpp.jpg"),
                ),
                ("Rust", None, include_bytes!("../assets/ui/rust.jpg")),
            ];
            for pair in options.chunks(2) {
                ui.horizontal(|ui| {
                    for &(label, lang, bytes) in pair {
                        let (b, q) = ui.allocate_exact_size(
                            vec2((w - 6.) * 0.5, 56.),
                            if lang.is_some() {
                                Sense::click()
                            } else {
                                Sense::hover()
                            },
                        );
                        let p = ui.painter();
                        p.rect_filled(
                            b,
                            6.,
                            if q.hovered() && lang.is_some() {
                                HOVER
                            } else {
                                RAISED
                            },
                        );
                        let icon = Rect::from_center_size(
                            b.left_center() + vec2(23., 0.),
                            Vec2::splat(33.),
                        );
                        if !bytes.is_empty() {
                            let id = Id::new(("lang", label));
                            let im = ui
                                .ctx()
                                .data(|d| d.get_temp::<TextureHandle>(id))
                                .unwrap_or_else(|| {
                                    let img = image::load_from_memory(bytes).unwrap().to_rgba8();
                                    let h = ui.ctx().load_texture(
                                        label,
                                        ColorImage::from_rgba_unmultiplied(
                                            [img.width() as usize, img.height() as usize],
                                            &img,
                                        ),
                                        TextureOptions::LINEAR,
                                    );
                                    ui.ctx().data_mut(|d| d.insert_temp(id, h.clone()));
                                    h
                                });
                            p.image(
                                im.id(),
                                icon,
                                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                                if lang.is_some() {
                                    Color32::WHITE
                                } else {
                                    Color32::GRAY
                                },
                            );
                        } else {
                            p.text(icon.center(), Align2::CENTER_CENTER, "{}", bold(21.), RED);
                        }
                        p.text(
                            b.left_center() + vec2(46., -8.),
                            Align2::LEFT_CENTER,
                            label,
                            bold(13.),
                            if lang.is_some() { TEXT } else { DIM },
                        );
                        p.text(
                            b.left_center() + vec2(46., 10.),
                            Align2::LEFT_CENTER,
                            if label == "C++" {
                                "Modeling subset"
                            } else if lang.is_some() {
                                "Select"
                            } else {
                                "Unavailable"
                            },
                            font(if w < 325. { 9. } else { 11. }),
                            DIM,
                        );
                        if let Some(lang) = lang {
                            if q.clicked() {
                                out = Some(MenuAct::New(st, lang));
                                cards.choosing = None;
                            }
                        }
                    }
                });
            }
            if ui
                .add_sized([w, 32.], Button::new("Auto  /  Python + C++ + Rhai"))
                .clicked()
            {
                out = Some(MenuAct::New(st, Language::Auto));
                cards.choosing = None;
            }
        });
        if cancel || response.should_close() {
            cards.choosing = None;
        }
    }
    out
}

fn rename_project(old:&std::path::Path,label:&str)->Result<std::path::PathBuf,String>{
    let name=label.trim().trim_end_matches(".real").trim();
    if name.is_empty() || name.starts_with('.') || name.ends_with('.') || name.len()>120 ||
       name.chars().any(|c|c.is_control() || r#"/\:*?"<>|"#.contains(c)){
        return Err("Choose a short name without path characters.".into());
    }
    let target=old.with_file_name(format!("{name}.real"));
    if old==target{return Ok(target)}
    let reserved=std::fs::File::create_new(&target).map_err(|e|format!("Choose another name. {e}"))?;
    drop(reserved);
    if let Err(e)=std::fs::rename(old,&target){let _=std::fs::remove_file(&target);return Err(e.to_string())}
    Ok(target)
}

#[test]
fn studio_project_names(){
    let dir=std::env::temp_dir().join(format!("ru-projects-{}",std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p=dir.join("a.real");
    std::fs::write(&p,b"A").unwrap();
    std::fs::write(dir.join("b.real"),b"B").unwrap();
    assert!(rename_project(&p,"../move").is_err());
    assert!(rename_project(&p,"b").is_err());
    let dst=rename_project(&p,"My scene").unwrap();
    assert_eq!(std::fs::read(dst).unwrap(),b"A");
    assert_eq!(std::fs::read(dir.join("b.real")).unwrap(),b"B");
    std::fs::remove_dir_all(dir).unwrap();
}
