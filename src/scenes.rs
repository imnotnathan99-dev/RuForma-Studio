use super::*;
use crate::camera::Camera;
use glam::Vec3;

#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Curve {
    #[default]
    Smooth,
    Linear,
    EaseIn,
    EaseOut,
    Smoother,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Shot {
    pub frame: u32,
    pub eye: Vec3,
    pub target: Vec3,
    pub fov: f32,
    #[serde(default)]
    pub ease: Curve,
    #[serde(default)]
    pub straight: bool,
    #[serde(default)]
    pub cut: bool,
    #[serde(default)]
    pub name: String,
}

fn validate(track: &mut [Shot]) -> Result<(), String> {
    if track.len() > 100 {
        return Err("Up to 100 shots".into());
    }
    track.sort_by_key(|s| s.frame);
    if track.windows(2).any(|w| w[0].frame == w[1].frame) {
        return Err("Use different frames for each shot".into());
    }
    for k in track {
        if k.frame > anim::MAX
            || !k.eye.is_finite()
            || !k.target.is_finite()
            || k.eye.abs().max_element() > 100000.
            || k.target.abs().max_element() > 100000.
            || k.eye.distance(k.target) < 0.001
            || !(10.0..=110.).contains(&k.fov)
        {
            return Err("Check camera coordinates, frame 0–864000 and FOV 10–110".into());
        }
        k.name = k.name.chars().take(40).collect();
    }
    Ok(())
}

pub fn sample(cam: &mut Camera, track: &[Shot], frame: f32) {
    if track.is_empty() {
        return;
    }
    let i = track.partition_point(|k| k.frame as f32 <= frame);
    let a = &track[i.saturating_sub(1)];
    let b = &track[i.min(track.len() - 1)];
    let t = if b.cut || a.frame == b.frame {
        0.
    } else {
        ((frame - a.frame as f32) / (b.frame - a.frame) as f32).clamp(0., 1.)
    };
    let t = match b.ease {
        Curve::Linear => t,
        Curve::Smooth => t * t * (3. - 2. * t),
        Curve::EaseIn => t * t,
        Curve::EaseOut => t * (2. - t),
        Curve::Smoother => t * t * t * (10. + t * (6. * t - 15.)),
    };
    let u = a.eye - a.target;
    let v = b.eye - b.target;
    let yaw = u.y.atan2(u.x);
    let delta = v.y.atan2(v.x) - yaw;
    let pitch = |x: Vec3| x.z.atan2(x.truncate().length());
    let line = u.lerp(v, t);
    if b.straight && line.length() > 0.001 {
        cam.snap_to(
            a.target.lerp(b.target, t),
            line.length(),
            line.y.atan2(line.x),
            pitch(line),
            (a.fov * (1. - t) + b.fov * t).to_radians(),
        );
        return;
    }
    cam.snap_to(
        a.target.lerp(b.target, t),
        u.length() * (1. - t) + v.length() * t,
        yaw + delta.sin().atan2(delta.cos()) * t,
        pitch(u) * (1. - t) + pitch(v) * t,
        (a.fov * (1. - t) + b.fov * t).to_radians(),
    );
}

fn frame_arg(args: &serde_json::Value) -> Result<u32, String> {
    args["frame"]
        .as_u64()
        .filter(|f| *f <= anim::MAX as u64)
        .map(|f| f as u32)
        .ok_or_else(|| "Choose frame 0–864000".into())
}

pub fn tool(ed: &mut Editor, args: &serde_json::Value) -> Result<String, String> {
    match args["action"].as_str().unwrap_or("list") {
        "list" => {}
        "preview" => {
            let frame = frame_arg(args)?;
            if ed.scene.shots.is_empty() {
                return Err("Add camera shots first".into());
            }
            ed.enter_anim();
            ed.play = false;
            ed.seek(frame as f32);
            sample(&mut ed.cam, &ed.scene.shots, frame as f32);
        }
        action @ ("set" | "clear" | "merge" | "remove" | "move") => {
            let mut track = ed.scene.shots.clone();
            match action {
                "clear" => track.clear(),
                "move" | "remove" => {
                    let f = frame_arg(args)?;
                    let i = track
                        .iter()
                        .position(|k| k.frame == f)
                        .ok_or("No shot at that frame")?;
                    if action == "remove" {
                        track.remove(i);
                    } else {
                        track[i].frame = serde_json::from_value(args["to_frame"].clone())
                            .map_err(|_| "Specify to_frame")?;
                    }
                }
                _ => {
                    let mut keys: Vec<Shot> =
                        serde_json::from_value(args["shots"].clone()).map_err(|e| e.to_string())?;
                    validate(&mut keys)?;
                    if action == "set" {
                        track.clear()
                    } else {
                        track.retain(|k| !keys.iter().any(|x| x.frame == k.frame));
                    }
                    track.extend(keys);
                }
            }
            validate(&mut track)?;
            ed.push("Camera sequence");
            if let Some(k) = track.last() {
                ed.scene.clip.length = ed.scene.clip.length.max(k.frame);
            }
            ed.scene.shots = track;
        }
        "play" => {
            if ed.scene.shots.is_empty() {
                return Err("Add camera shots first".into());
            }
            ed.enter_anim();
            ed.seek(0.);
            ed.play = true;
        }
        _ => return Err("Use list, set, merge, move, remove, preview, play or clear".into()),
    }
    serde_json::to_string(&ed.scene.shots).map_err(|e| e.to_string())
}

pub fn panel(ctx: &Context, ed: &mut Editor, open: &mut bool, media:&mut crate::media::Media) {
    if !*open || !ed.anim {
        return;
    }
    let mut export=false;
    let mut play = false;
    Window::new("Scenes").collapsible(false).resizable(false).max_height((ctx.screen_rect().height()-64.).max(100.)).open(open).vscroll(true).show(ctx,|ui|{
        ui.set_width((ctx.screen_rect().width()-52.).min(355.));
        let frame=ed.at.round() as u32;
        ui.label(format!("Camera  /  Frame {frame}  /  60 fps"));
        if ui.button("Export scene as MP4").clicked(){export=true;}
        let mut cursor=frame;
        if ui.add(Slider::new(&mut cursor,0..=ed.scene.clip.length).text("Scrub")).changed(){
            ed.play=false; ed.seek(cursor as f32);sample(&mut ed.cam,&ed.scene.shots,ed.at);
        }
        let mut fov=ed.cam.fov.to_degrees();
        if ui.add(Slider::new(&mut fov,10.0..=110.).text("Lens FOV")).changed(){ed.cam.fov=fov.to_radians();}
        ui.horizontal_wrapped(|ui|{
            for (title,cut) in [("Key view",false),("Hard cut",true)] {
                if ui.button(title).clicked(){
                    let mut shots=ed.scene.shots.clone();
                    shots.retain(|k|k.frame!=frame);
                    shots.push(Shot{frame,eye:ed.cam.eye(),target:ed.cam.target,fov,cut,ease:Curve::Smooth,straight:false,name:format!("Shot {frame}")});
                    match validate(&mut shots){Ok(())=>{ed.push("Capture camera");ed.scene.shots=shots;},Err(e)=>ed.err(e)}
                }
            }
            if ui.button("Play sequence").clicked(){play=true;}
        });
        ui.horizontal_wrapped(|ui|{
            for (title,factor,turn) in [("Push in",0.62,0.),("Pull back",1.6,0.),("Orbit 90°",1.,std::f32::consts::FRAC_PI_2),("Hold",1.,0.)]{
                if ui.button(title).clicked(){
                    let end=frame.saturating_add(120);
                    if end>anim::MAX || ed.scene.shots.iter().any(|k|k.frame>frame && k.frame<=end){
                        ed.err("Choose two free seconds after the playhead");
                    }else{
                        let at=ed.cam.target;
                        let eye=ed.cam.eye();
                        let next=at+glam::Quat::from_rotation_z(turn)*(eye-at)*factor;
                        let mut track=ed.scene.shots.clone();
                        if !track.iter().any(|k|k.frame==frame){track.push(Shot{frame,eye,target:at,fov,cut:false,ease:Curve::Smooth,straight:false,name:format!("Shot {frame}")});}
                        track.push(Shot{frame:end,eye:next,target:at,fov,cut:false,ease:Curve::Smoother,straight:false,name:title.into()});
                        match validate(&mut track){
                            Ok(())=>{ed.push("Camera move");ed.scene.shots=track;ed.scene.clip.length=ed.scene.clip.length.max(end);ed.play=false;ed.seek(end as f32);sample(&mut ed.cam,&ed.scene.shots,ed.at);}
                            Err(e)=>ed.err(e),
                        }
                    }
                }
            }
        });
        ui.label(RichText::new("Move the camera, scrub to a frame, then capture a view. Keys glide between shots. Cuts switch instantly.").color(DIM));
        let total=ed.scene.shots.len();
        for (i,k) in ed.scene.shots.clone().iter().enumerate(){
            ui.separator();
            ui.horizontal_wrapped(|ui|{
                if ui.button(format!("{}  {}",k.frame,k.name)).clicked(){
                    ed.play=false; ed.seek(k.frame as f32); sample(&mut ed.cam,&ed.scene.shots,ed.at);
                }
                if ui.button(if k.cut{"Cut"}else{"Glide"}).clicked(){ed.push("Shot transition");ed.scene.shots[i].cut=!k.cut;}
                if ui.button("Move here").clicked(){
                    if let Err(e)=tool(ed,&serde_json::json!({"action":"move","frame":k.frame,"to_frame":frame})){ed.err(e)}
                }
                if ui.button("Delete").clicked(){ed.push("Delete shot");ed.scene.shots.remove(i);}
            });
            if !k.cut && i>0 && ed.scene.shots.get(i).is_some_and(|s|s.frame==k.frame){
              ui.horizontal_wrapped(|ui|{
                ComboBox::from_id_salt(("curve",i)).selected_text(format!("{:?}",k.ease)).show_ui(ui,|ui|{
                    for c in [Curve::Smooth,Curve::Linear,Curve::EaseIn,Curve::EaseOut,Curve::Smoother]{
                        if ui.selectable_label(k.ease==c,format!("{c:?}")).clicked(){ed.push("Camera easing");ed.scene.shots[i].ease=c;}
                    }
                });
                if ui.button(if k.straight{"Straight"}else{"Orbit"}).clicked(){ed.push("Camera path");ed.scene.shots[i].straight=!k.straight}
              });
            }
            if ed.scene.shots.len()!=total {break;}

        }
    });
    if export {ed.play=false;media.scene_movie(ed);*open=false;return;}
    if play {
        match tool(ed, &serde_json::json!({"action":"play"})) {
            Ok(_) => *open = false,
            Err(e) => ed.err(e),
        }
    }
}

#[test]
fn studio_camera_sequence() {
    let mut e = Editor::new(Scene::default());
    let v = serde_json::json!({"action":"set","shots":[{"eye":[0,4,0],"target":[0,0,0],"fov":60,"frame":60},{"eye":[4,0,0],"target":[0,0,0],"fov":40,"frame":0}]});
    tool(&mut e, &v).unwrap();
    sample(&mut e.cam, &e.scene.shots, 30.);
    assert!((e.cam.fov.to_degrees() - 50.).abs() < 0.01);
    e.scene.shots[1].cut = true;
    sample(&mut e.cam, &e.scene.shots, 59.);
    assert!(e.cam.eye().distance(Vec3::X * 4.) < 0.01);
    assert!(tool(
        &mut e,
        &serde_json::json!({"action":"set","shots":[v["shots"][0],v["shots"][0]]})
    )
    .is_err());
    assert_eq!(e.scene.shots.len(), 2);
    let mut shot = v["shots"][0].clone();
    shot["straight"] = true.into();
    shot["ease"] = "linear".into();
    tool(
        &mut e,
        &serde_json::json!({"action":"merge","shots":[shot]}),
    )
    .unwrap();
    tool(&mut e, &serde_json::json!({"action":"preview","frame":15})).unwrap();
    assert!(e.cam.eye().distance(Vec3::new(3., 1., 0.)) < 0.01);
    assert!(tool(
        &mut e,
        &serde_json::json!({"action":"move","frame":60,"to_frame":0})
    )
    .is_err());
    tool(
        &mut e,
        &serde_json::json!({"action":"move","frame":60,"to_frame":120}),
    )
    .unwrap();
    assert_eq!(e.scene.shots[1].frame, 120);
}
