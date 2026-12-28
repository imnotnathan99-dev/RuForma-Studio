use egui::*;
use std::sync::{Mutex,OnceLock};
use std::time::{Duration,Instant};

#[derive(serde::Deserialize,Clone)]
struct Status { active:u32, busy:bool, notice:String }
static RESULT: Mutex<Option<Status>>=Mutex::new(None);
static NEXT: Mutex<Option<Instant>>=Mutex::new(None);
static SESSION: OnceLock<String>=OnceLock::new();

pub fn draw(ctx:&Context, view:Option<Rect>) {
    let mut next=NEXT.lock().unwrap();
    if ctx.input(|i| i.focused) && next.is_none_or(|t|Instant::now()>=t) {
        *next=Some(Instant::now()+Duration::from_secs(120));
        let ctx=ctx.clone();
        std::thread::spawn(move || {
            let id=SESSION.get_or_init(||crate::link::new_key()[..32].to_owned());
            let result=ureq::post("https://ruforma-mcp.imo-ruforma.workers.dev/presence")
                .timeout(Duration::from_secs(10)).set("X-Session",id).send_bytes(&[])
                .ok().and_then(|r|r.into_string().ok()).and_then(|s|serde_json::from_str(&s).ok());
            *RESULT.lock().unwrap()=result;
            ctx.request_repaint();
        });
    }
    drop(next);
    ctx.request_repaint_after(Duration::from_secs(120));
    let state=RESULT.lock().unwrap().clone();
    let p=ctx.layer_painter(LayerId::new(Order::Middle, Id::new("active sessions")));
    let corner=if let Some(r)=view {r.right_bottom()-vec2(10.,8.)}else{ctx.screen_rect().right_bottom()-vec2(10.,if ctx.screen_rect().width()<570.{78.}else{15.})};
    let b=Rect::from_min_size(corner-vec2(106.,24.),vec2(106.,24.));
    p.rect_filled(b,6.,Color32::from_black_alpha(205));
    p.circle_filled(b.left_center()+vec2(11.,0.),3.5,if state.is_some(){crate::theme::GREEN}else{Color32::GRAY});
    let label=state.as_ref().map(|s|format!("{} online",s.active)).unwrap_or_else(||"— online".to_owned());
    p.text(b.right_center()-vec2(9.,0.),Align2::RIGHT_CENTER,label,crate::theme::font(12.),Color32::WHITE);
    let Some(s)=state else{return;};
    let id=Id::new("traffic dismissed");
    if !s.busy && s.notice.is_empty(){ctx.data_mut(|d|d.remove::<String>(id));return;}
    let msg=if s.notice.is_empty(){"High traffic. AI requests may take longer.".to_string()}else{s.notice};
    if ctx.data(|d|d.get_temp::<String>(id)).as_ref()==Some(&msg){return;}
    let mut show=true;
    Window::new("Service notice").open(&mut show).anchor(Align2::CENTER_TOP,vec2(0.,38.)).collapsible(false).resizable(false).show(ctx,|ui|{
        ui.set_max_width(300.);
        ui.label(&msg);
        if ui.button("Dismiss").clicked(){ui.data_mut(|d|d.insert_temp(id,msg.clone()));}
    });
    if !show{ctx.data_mut(|d|d.insert_temp(id,msg));}
}
