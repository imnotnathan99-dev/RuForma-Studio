use super::*;
use crate::scene::Language;
#[derive(Default)]
pub(super) struct Workspace {
    pub choose:bool,
    pub code:bool,
    pub orbit:Option<(camera::Camera,f64)>,
    job:Option<(u64,Receiver<BuildResult>)>,
    output:String,
    tool:usize,
}
impl App {
    pub(super) fn start_orbit(&mut self){
        let ids=&self.ed.sel;
        let Some((a,b))=self.ed.scene.bounds(&|o|o.visible&&!o.soft()&&ids.contains(&o.id)) else{
            self.ed.err("Select the model or its parts first");return;
        };
        let cam=self.ed.cam;
        self.work.orbit=Some((cam,self.ed.now));
        self.view.stop_pad();
        self.sheet=None;
        let fov=42f32.to_radians();
        let aspect=(self.view_rect.width()/self.view_rect.height().max(1.)).clamp(0.2,1.);
        let d=(b-a).length().max(0.1)*0.56/(fov*0.5).sin()/aspect;
        self.ed.cam.snap_to((a+b)*0.5,d,cam.yaw,0.22,fov);
    }
    pub(super) fn orbit_frame(&mut self,ctx:&Context,now:f64)->bool{
        let Some((cam,t))=self.work.orbit else{return false};
        let dt=(now-t) as f32;
        if dt>=12. || ctx.input(|i|i.key_pressed(Key::Escape)||(dt>0.35 && i.pointer.any_click())){
            self.ed.cam=cam;self.work.orbit=None;return false
        }
        self.ed.cam.yaw=cam.yaw+std::f32::consts::TAU*dt/12.;
        self.ed.cam.pitch=0.22+0.09*(dt*std::f32::consts::TAU/12.).sin();
        self.view.clean=true;
        CentralPanel::default().frame(egui::Frame::new().fill(BG)).show(ctx,|ui|{
            self.view.show(ui,&mut self.ed,&self.rd,false);
        });
        self.view.clean=false;
        ctx.request_repaint();true
    }
    pub(super) fn workspace_ui(&mut self,ctx:&Context){
        if self.work.choose {
            egui::Modal::new(Id::new("layout")).show(ctx,|ui|{
                let w=(ctx.screen_rect().width()-54.).clamp(160.,340.);
                ui.set_width(w);
                ui.heading("Choose your workspace");
                egui::ComboBox::from_id_salt("language").selected_text(self.ed.scene.language.title()).show_ui(ui,|ui|{
                    for l in [Language::Auto,Language::Python,Language::Cpp,Language::Rhai]{
                        if ui.selectable_value(&mut self.ed.scene.language,l,l.title()).changed(){self.ed.dirty=true;}
                    }
                });
                for (manual,name,desc) in [(false,"MCP sandbox","Compact tools and a clear viewport"),(true,"Manual","Full ribbon, Explorer and Properties")]{
                    if ui.add_sized([w,42.],Button::new(name)).clicked(){
                        compact::set_classic(ctx,manual);
                        self.side=manual;self.panels.props_hidden=false;self.panels.explorer_hidden=false;
                        self.work.choose=false;self.sheet=None;self.fullscreen=false;
                    }
                    ui.small(desc);
                }
            });
        }
        if let Some((revision,rx))=self.work.job.take(){
            match rx.try_recv(){
                Ok(Ok((mut result,text,_))) if revision==self.ed.revision && self.ed.modal.is_none()=>{
                    if result.dirty {
                        result.leave_anim();self.ed.leave_anim();
                        self.ed.push("Run script");self.ed.set_mode(Mode::Object);
                        self.ed.use_geometry(&mut result);
                        self.ed.scene=result.scene;self.ed.sel=result.sel;self.ed.frame_sel();
                    }
                    self.work.output=text;
                }
                Ok(Ok(_))=>self.work.output="Scene changed. Run again to apply.".into(),
                Ok(Err(e))=>self.work.output=e,
                Err(TryRecvError::Empty)=>{self.work.job=Some((revision,rx));ctx.request_repaint_after(std::time::Duration::from_millis(120));}
                Err(_)=>self.work.output="Script stopped. Scene unchanged.".into(),
            }
        }
        if !self.work.code{return}
        let mut open=true;
        Window::new("Script editor").open(&mut open).default_width(540.).vscroll(true)
          .max_height((ctx.screen_rect().height()-72.).max(120.)).show(ctx,|ui|{
            let lang=self.ed.scene.language;
            if lang!=Language::Auto{self.work.tool=match lang{Language::Cpp=>1,Language::Rhai=>2,_=>0};}
            ui.horizontal_wrapped(|ui|{
                for (i,n) in ["Python","C++","Rhai"].iter().enumerate(){
                    if lang==Language::Auto||self.work.tool==i{ui.selectable_value(&mut self.work.tool,i,*n);}
                }
            });
            let i=self.work.tool;
            let busy=self.work.job.is_some();
            let code=&mut self.ed.scene.programs[i];
            if code.is_empty() && ui.button("Insert starter").clicked(){
                *code=["import ruforma as rf\nrf.box('Base', (4,4,1), (0,0,0.5))","void build(){box(\"Base\",0,0,0.5,4,4,1,\"#a7acb5\");}","step(#{ op: \"add\", shape: \"Cube\", name: \"Base\" });"][i].into();
                self.ed.dirty=true;
            }
            if ui.add_enabled(!busy,TextEdit::multiline(code).code_editor().desired_rows(9).desired_width(f32::INFINITY)).changed(){self.ed.dirty=true;}
            let run=ui.add_enabled(!busy && !code.trim().is_empty() && self.building.is_none(),Button::new("Run")).clicked();
            if run {
                let args=serde_json::json!({"code":code.clone(),"look":false});
                let copy=self.ed.build_copy(i==0);
                let tool=["python","cpp","script"][i];
                let (tx,rx)=channel();
                let redraw=ctx.clone();
                self.work.output="Running…".into();
                self.work.job=Some((self.ed.revision,rx));
                let _=std::thread::Builder::new().stack_size(16<<20).spawn(move||{
                    let _=tx.send(model_job(copy,tool,&args,false));redraw.request_repaint();
                });
            }
            ui.label(&self.work.output);
        });
        self.work.code=open;
    }
}
