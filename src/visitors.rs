//! Display the cameras of approved MCP clients. These never enter the scene graph.
use crate::{camera::Camera, prims::{build,Prim,PrimOpts}, render::{self,DrawObj,Frame,Geo}, scene::{Material,new_id}};
use egui::{Color32,Context,Painter,Pos2,Rect,vec2};
use glam::{Vec3,Mat4,Quat};
use std::{collections::VecDeque,sync::Arc};

struct Guest {
    name:String,
    seen:f64,
    ids:[u64;9], work_until:f64, gait:f32, size:f32,
    position:Option<Vec3>,
    facing:Vec3,
    goal:Option<Camera>,
    tour:VecDeque<Camera>,
    next:f64,
    label:Option<Pos2>,
}

#[derive(Default)]
pub struct Guests {
    clients:Vec<Guest>,
    cube:Option<Arc<Geo>>,
    pub hidden:bool,
}

impl Guests {
    pub fn visit(&mut self, name:&str, now:f64, route:Vec<Camera>) {
        let g=if let Some(i)=self.clients.iter().position(|g|g.name==name) {
            &mut self.clients[i]
        } else {
            if self.clients.len()>=16 {self.clients.remove(0);}
            self.clients.push(Guest{name:name.to_owned(),seen:now,ids:std::array::from_fn(|_|new_id()),work_until:0.,gait:0.,size:0.,
                position:None,facing:Vec3::Y,goal:None,tour:VecDeque::new(),next:0.,label:None});
            self.clients.last_mut().unwrap()
        };
        g.seen=now;
        if !route.is_empty() { g.tour=route.into(); g.next=now; }
    }
    pub fn build(&mut self,name:&str,now:f64){
        if let Some(g)=self.clients.iter_mut().find(|g|g.name==name){g.work_until=now+5.;}
    }
    pub fn retain(&mut self, online:bool, approved:&[String], now:f64) {
        self.clients.retain(|g|online && approved.contains(&g.name) && now-g.seen<crate::REST as f64);
    }
    pub fn reset_view(&mut self) {
        for g in &mut self.clients {g.goal=None;g.tour.clear();g.position=None;g.label=None;}
    }
    pub fn draw(&mut self, f:&mut Frame, ctx:&Context, now:f64, r:Rect, dt:f32) {
        if self.hidden || self.clients.is_empty() {return;}
        let cube=self.cube.get_or_insert_with(|| {
            let mesh=build(Prim::Cube,&PrimOpts{size:Vec3::ONE,..Prim::Cube.defaults()});
            Arc::new(render::geo(&mesh,0.,None,true))
        });
        let cam=f.cam;
        for (i,g) in self.clients.iter_mut().enumerate() {
            if g.position.is_none(){g.size=(cam.dist*0.065).clamp(0.15,1.25);}
            let size=g.size;
            let working=now<g.work_until;
            let clock=now as f32;
            if now>=g.next && !g.tour.is_empty() {g.goal=g.tour.pop_front();g.next=now+0.82;}
            let focus=g.goal.map_or(cam.target,|c|c.target).with_z(0.);
            let angle=i as f32*2.4+if working {0.} else {(clock*0.65).sin()*0.92};
            let goal=focus+Vec3::new(angle.cos(),angle.sin(),0.)*size*(if working {1.65}else{3.2}+i as f32*0.6);
            let pos=g.position.get_or_insert(goal+Vec3::Y*size*1.2);
            let delta=goal-*pos;
            let step=delta.clamp_length_max(size*dt.clamp(0.,0.1)*4.);
            *pos+=step;
            g.gait+=step.length()/size*4.;
            let stride=(step.length()/size*28.).min(1.)*g.gait.sin();
            let dir=if delta.length()>size*0.18{delta}else{focus-*pos};
            g.facing=dir.normalize_or(Vec3::Y);
            let jump=if working {((5.-(g.work_until-now)) as f32/0.72).clamp(0.,1.)}else{0.};
            let center=*pos+Vec3::Z*size*(0.83+0.09*stride.abs()+8.*jump*(1.-jump));
            let px=cam.px(center,r.height().max(1.));
            g.label=None;
            if px<=0. || cam.eye().distance(center)<size {continue;}
            let Some(point)=cam.project(center,glam::Vec2::new(r.width(),r.height())) else {continue};
            let at=r.min+vec2(point.x,point.y);
            if !r.expand(24.).contains(at) {continue;}
            g.label=Some(at-vec2(0.,size/px*0.85+14.));
            let rot=Quat::from_rotation_z(-g.facing.x.atan2(g.facing.y));
            let color=match g.name.as_str() {
                "Claude"=>[1.,0.38,0.16,1.], "ChatGPT"=>[0.07,0.86,0.65,1.],
                "Gemini"=>[0.26,0.55,1.,1.], _=>[1.,0.12,0.23,1.]
            };
            let dark=[0.10,0.12,0.17,1.];
            let swing=if working {0.9+0.75*(clock*10.).sin()}else{stride*0.55};
            let arm=Quat::from_rotation_x(swing);
            let hand=Vec3::new(0.65,0.,0.13)+arm*Vec3::new(0.,0.,-0.44);
            let hammer=Quat::from_rotation_x(swing-1.1);
            let bar=hammer*Vec3::Z;
            let id=Quat::IDENTITY;
            for (j,(offset,scale,tint,glow,q)) in [
                (Vec3::ZERO,Vec3::ONE,color,0.22,id),
                (Vec3::Y*0.51,Vec3::new(0.81,0.07,0.43),[0.03,0.03,0.05,1.],0.,id),
                (Vec3::Y*0.56,Vec3::new(0.43,0.04,0.12),[1.;4],1.5,id),
                (Vec3::new(-0.26,stride*0.29,-0.66+stride.max(0.)*0.18),Vec3::new(0.32,0.49,0.34),dark,0.,id),
                (Vec3::new(0.26,-stride*0.29,-0.66+(-stride).max(0.)*0.18),Vec3::new(0.32,0.49,0.34),dark,0.,id),
                (Vec3::new(-0.64,-stride*0.22,-0.11),Vec3::new(0.24,0.29,0.53),color,0.,Quat::from_rotation_x(-stride*0.5)),
                (hand+arm*Vec3::Z*0.18,Vec3::new(0.25,0.28,0.59),color,0.,arm),
                (hand+bar*0.27,Vec3::new(0.12,0.12,0.96),[0.56,0.26,0.08,1.],0.,hammer),
                (hand+bar*0.74,Vec3::new(0.32,0.63,0.32),[0.51,0.6,0.74,1.],0.,hammer)
            ].into_iter().take(if working{9}else{7}).enumerate() {
                let model=Mat4::from_scale_rotation_translation(scale*size,rot*q,center+rot*offset*size);
                f.objs.push(DrawObj{id:g.ids[j],ver:u64::MAX,model,geo:Some(cube.clone()),
                    mats:vec![Material{color:tint,emission:glow,roughness:0.27,..Default::default()}],
                    selected:false,active:false,wire:false,bb:(Vec3::splat(-0.5),Vec3::splat(0.5))});
            }
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
    }
    pub fn labels(&self,p:&Painter,r:Rect) {
        if self.hidden {return;}
        let p=p.with_clip_rect(r);
        for g in &self.clients {
            let Some(at)=g.label else {continue};
            let text=p.layout_no_wrap(g.name.clone(),crate::theme::bold(12.),Color32::WHITE);
            let b=Rect::from_center_size(at,text.size()+vec2(17.,9.));
            p.rect_filled(b,5.,Color32::from_black_alpha(214));
            p.galley(b.min+vec2(8.5,4.5),text,Color32::WHITE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn studio_guest_camera() {
        let mut ed=crate::editor::Editor::new(crate::starter(crate::Start::Cube));
        let eye=ed.cam.eye();
        let mut route=vec![];
        crate::agent::run_tracked(&mut ed,"look_around",&serde_json::json!({"from":[2.,-5.,3.],"at":[0.,0.,1.]}),&mut route).unwrap();
        assert!(eye.distance(ed.cam.eye())<0.0001);
        assert!(route[0].eye().distance(Vec3::new(2.,-5.,3.))<0.001);
        let mut guests=Guests::default();
        guests.visit("Claude",0.,route);
        let mut frame=ed.frame();
        guests.draw(&mut frame,&Context::default(),0.,Rect::from_min_size(Pos2::ZERO,vec2(640.,360.)),0.016);
        assert_eq!(frame.objs.len(),8);
        guests.build("Claude",0.);
        let mut frame=ed.frame();
        guests.draw(&mut frame,&Context::default(),0.35,Rect::from_min_size(Pos2::ZERO,vec2(640.,360.)),0.016);
        assert_eq!(frame.objs.len(),10);
        assert_eq!(ed.frame().objs.len(),1);
        guests.retain(false,&["Claude".into()],1.);
        assert!(guests.clients.is_empty());
    }
    #[test]
    fn studio_starter_dummy() {
        let mut ed=crate::editor::Editor::new(crate::starter(crate::Start::Dummy));
        ed.insert(crate::io::dummy().unwrap(),"Dummy",Some(2.));
        let (a,b)=ed.scene.bounds(&|o|o.visible).unwrap();
        assert!(a.z.abs()<0.01 && (b.z-a.z)>1.);
        assert!(!ed.frame().objs.is_empty());
    }
    #[test]
    fn studio_environment_roundtrip() {
        let old:crate::light::Sky=serde_json::from_str(r#"{"time":15}"#).unwrap();
        assert!(!old.plain);
        let mut sc=crate::starter(crate::Start::Empty);
        sc.sky.plain=true;
        let restored:crate::scene::Scene=serde_json::from_slice(&serde_json::to_vec(&sc).unwrap()).unwrap();
        assert!(restored.sky.plain && restored.objects.is_empty());
        assert_eq!(restored.sky.day().up.x,restored.sky.day().up.z);
    }
}
