//! Terms of use and copyright.
use super::*;

/// Where the "is it open" flag lives, so the menu and the editor can both set it.
pub(crate) fn open(ctx: &Context) { ctx.data_mut(|d| d.insert_temp(Id::new("about open"), true)); }

const TEXT_BLOCKS: [(&str, &str); 8] = [
    ("Copyright", "RuForma Studio © 2026 @imnotnathan99 (IMO).\nCreator: @imnotnathan99."),
    ("Opening music", "Song: Netrum & Halvorsen - Phoenix [NCS Release]\nMusic provided by NoCopyrightSounds\nFree Download/Stream: https://ncs.io/phoenix"),
    ("Licence", "Free software under the GNU General Public License v3.0. You may use, study, share and change it under that licence. The source is at github.com/imnotnathan99-dev/RuForma-Studio."),
    ("Discord", "Join the IMO server: discord.gg/RjJZKQFVKd"),
    ("Terms of use", "The app is provided as is, without any warranty, as far as the law allows. Save copies of important work. Only import and share files you have the right to use."),
    ("Your files and AI", "Projects are saved on your device. A random session ID expires shortly after you leave and is used for the online count. If you connect an AI, the app exchanges scene details, screenshots and videos with it through the server you set. Approve only an AI you trust."),
    ("Crash dummy", "\"Crash Dummy\" by robomax (sketchfab.com/robomax), CC BY-NC 4.0 (creativecommons.org/licenses/by-nc/4.0). Non-commercial use only."),
    ("Other credits", "Fonts and sounds keep their own licences. Minecraft is a trademark of Mojang. This app is not affiliated with Mojang."),
];

impl App {
    pub(crate) fn about_window(&mut self, ctx: &Context) {
        let id = Id::new("about open");
        if !ctx.data(|d| d.get_temp::<bool>(id)).unwrap_or(false) { return; }
        let mut shown = true;
        let s = ctx.screen_rect().size();
        Window::new(RichText::new("Terms and copyright").font(bold(16.0))).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, Vec2::ZERO).open(&mut shown).show(ctx, |ui| {
            ui.set_width((s.x - 48.0).min(440.0));
            ScrollArea::vertical().max_height((s.y - 100.0).max(120.0)).show(ui, |ui| { for (head, body) in TEXT_BLOCKS {
                ui.label(RichText::new(head).font(bold(14.0)).color(Color32::WHITE));
                ui.add(Label::new(RichText::new(body).color(DIM)).wrap());
                ui.add_space(8.0);
                }
                if ui.small_button("Panel").clicked(){if self.admin.open {self.admin=Default::default();} else {self.admin.open=true;}}
                if self.admin.open {self.admin.draw(ui);}
            });
        });
        if !shown || ctx.input(|i| i.key_pressed(Key::Escape)) { self.admin=Default::default(); ctx.data_mut(|d| d.insert_temp(id, false)); }
    }
}

#[derive(Default)]
pub(crate) struct Panel {
    open:bool,
    password:String,
    status:String,
    pending:Option<std::sync::mpsc::Receiver<String>>,
}

#[derive(serde::Deserialize)]
struct Usage { active:u32, rooms:u32, requests:u64, limit:u32 }

impl Panel {
    #[cfg(target_os="android")]
    pub(crate) fn paste(&mut self,code:&str){
        if self.open {self.password=code.trim().to_owned();self.status.clear();}
    }
    fn draw(&mut self,ui:&mut Ui) {
        ui.separator();
        ui.label("RuForma MCP");
        ui.add(TextEdit::singleline(&mut self.password).password(true).hint_text("Admin password"));
        #[cfg(target_os="android")]
        if ui.button("Paste code").clicked(){crate::mobile::ask("pastePanel".into());}
        if ui.add_enabled(self.pending.is_none() && !self.password.is_empty(),Button::new("View usage")).clicked(){
            let password=std::mem::take(&mut self.password).trim().to_owned();
            let (tx,rx)=std::sync::mpsc::channel();
            self.pending=Some(rx);
            self.status="Checking…".into();
            let wake=ui.ctx().clone();
            std::thread::spawn(move||{
                let response=ureq::AgentBuilder::new().redirects(0).build()
                    .post("https://ruforma-mcp.imo-ruforma.workers.dev/admin/usage")
                    .timeout(std::time::Duration::from_secs(10))
                    .send_string(&password);
                let message=match response {
                    Ok(r)=>match r.into_string().ok().and_then(|s|serde_json::from_str::<Usage>(&s).ok()) {
                        Some(u)=>format!("App sessions online   {}\nMCP rooms active in 5 min   {}\nMCP POSTs today (UTC)   {}\nTraffic warning at   {} sessions\nNo per-user request cap",u.active,u.rooms,u.requests,u.limit),
                        None=>"Usage data unavailable".into(),
                    },
                    Err(ureq::Error::Status(403,_))=>"Incorrect password".into(),
                    Err(ureq::Error::Status(429,_))=>"Too many attempts. Try again in a minute.".into(),
                    _=>"Usage service unavailable".into(),
                };
                let _=tx.send(message);
                wake.request_repaint();
            });
        }
        if let Some(rx)=&self.pending {
            if let Ok(s)=rx.try_recv(){self.status=s;self.pending=None;}
        }
        ui.label(&self.status);
        if ui.button("Close panel").clicked(){*self=Self::default();}
    }
}
