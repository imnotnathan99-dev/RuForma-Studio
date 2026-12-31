// Static character import. Fit in world space so every mesh uses the same skeleton.
use super::*;

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Mode { #[default] Auto, Human, Animal, Rigid, Flexible, Keep }

fn detect(label: &str, objects: &[Object]) -> Mode {
    let words = |s: &str, names: &[&str]| s.split(|c: char| !c.is_ascii_alphabetic())
        .any(|w| names.iter().any(|n| w.eq_ignore_ascii_case(n)));
    for name in std::iter::once(label).chain(objects.iter().map(|o|o.name.as_str())) {
        if words(name,&["dog","cat","horse","wolf","fox","puppy","kitten","quadruped","deer","lion","tiger","kitsune"]) {
            return Mode::Animal;
        }
    }
    let mut head=false;
    let mut torso=false;
    let mut limbs=0;
    for o in objects {
        let n=o.name.to_ascii_lowercase();
        head |= n=="head";
        torso |= n.contains("torso") || n=="body";
        limbs += usize::from(n.contains("arm") || n.contains("leg"));
    }
    if (head && torso && limbs>=2) || std::iter::once(label).chain(objects.iter().map(|o|o.name.as_str()))
        .any(|n|words(n,&["avatar","character","humanoid","human","dummy","npc","mannequin","r6","r15","noob"])) {
        Mode::Human
    } else { Mode::Keep }
}

// Joint endpoints use fractions of the character's full bounds. Local forward is -Y.
fn skeleton(lo: Vec3, hi: Vec3, animal: bool) -> Vec<BoneIn> {
    let d=hi-lo;
    let c=(lo+hi)*0.5;
    let p=|x,y,z|Vec3::new(c.x+x*d.x,c.y+y*d.y,lo.z+z*d.z);
    let mut list=Vec::new();
    let mut add=|name:&str,parent:&str,from:Vec3,to:Vec3,r:f32|{
        list.push(BoneIn{name:name.into(),parent:(!parent.is_empty()).then(||parent.into()),
            from,to,thickness:Some(r*d.z)});
    };
    if animal {
        add("Pelvis","",p(0.,0.22,0.57),p(0.,0.04,0.6),0.16);
        add("Spine","Pelvis",p(0.,0.04,0.6),p(0.,-0.21,0.64),0.17);
        add("Neck","Spine",p(0.,-0.21,0.64),p(0.,-0.32,0.82),0.11);
        add("Head","Neck",p(0.,-0.32,0.82),p(0.,-0.47,0.8),0.14);
        add("Tail","Pelvis",p(0.,0.22,0.6),p(0.,0.46,0.53),0.065);
        for (end,y,body) in [("Front",-0.2,"Spine"),("Hind",0.2,"Pelvis")] {
            for (side,x) in [("Left",0.235),("Right",-0.235)] {
                let a=format!("{side} {end} Thigh");
                let b=format!("{side} {end} Shin");
                let knee=p(x,y-0.025,0.31);
                let ankle=p(x,y,0.075);
                add(&a,body,p(x,y,0.57),knee,0.078);
                add(&b,&a,knee,ankle,0.055);
                add(&format!("{side} {end} Paw"),&b,ankle,p(x,y-0.068,0.035),0.05);
            }
        }
    } else {
        add("Pelvis","",p(0.,0.,0.46),p(0.,0.,0.55),0.093);
        add("Spine","Pelvis",p(0.,0.,0.55),p(0.,0.,0.72),0.105);
        add("Chest","Spine",p(0.,0.,0.72),p(0.,0.,0.805),0.105);
        add("Neck","Chest",p(0.,0.,0.805),p(0.,0.,0.855),0.045);
        add("Head","Neck",p(0.,0.,0.855),p(0.,0.,0.985),0.095);
        let width=d.x/d.z;
        let drop=((0.94-width)/0.52).clamp(0.,1.)*0.36;
        for (side,s) in [("Left",1.),("Right",-1.)] {
            let arm=format!("{side} UpperArm");
            let fore=format!("{side} Forearm");
            let shoulder=p(s*(0.108/width).min(0.31),0.,0.765);
            let wrist=p(s*0.416,0.,0.765-drop*0.84);
            let elbow=shoulder.lerp(wrist,0.51)+Vec3::Y*d.y*0.047;
            add(&arm,"Chest",shoulder,elbow,0.058);
            add(&fore,&arm,elbow,wrist,0.049);
            add(&format!("{side} Hand"),&fore,wrist,p(s*0.49,0.,0.765-drop),0.046);
            let x=s*(0.062/width).min(0.20);
            let thigh=format!("{side} Thigh");
            let shin=format!("{side} Shin");
            let knee=p(x,-0.035,0.255);
            let ankle=p(x,0.,0.055);
            add(&thigh,"Pelvis",p(x,0.,0.47),knee,0.07);
            add(&shin,&thigh,knee,ankle,0.052);
            add(&format!("{side} Foot"),&shin,ankle,p(x,-0.32,0.027),0.049);
        }
    }
    list
}

// Match named block-avatar pivots to the imported parts, including scaled avatars.
fn fit_segments(sc:&Scene,plan:&mut [BoneIn]) {
    let mut boxes=HashMap::new();
    for o in &sc.objects {
        if o.mesh.faces.is_empty(){continue}
        let m=o.mat();
        let (a,b)=o.mesh.pos.iter().map(|p|m.transform_point3(*p)).fold((Vec3::MAX,Vec3::MIN),
            |(a,b),v|(a.min(v),b.max(v)));
        boxes.insert(o.name.to_ascii_lowercase().replace([' ','_','-'],""),(a,b));
    }
    let torso=boxes.get("uppertorso").or_else(||boxes.get("torso"));
    let Some(&(low,high))=torso else{return};
    if !boxes.contains_key("head"){return}
    let center=(low+high)*0.5;
    let base=boxes.get("lowertorso").map_or(low.z,|b|b.0.z);
    let mut set=|name:&str,a:Vec3,b:Vec3|{
        if a.distance(b)>0.0001 {
            if let Some(j)=plan.iter_mut().find(|j|j.name==name){j.from=a;j.to=b;}
        }
    };
    let z=|v:f32|Vec3::new(center.x,center.y,v);
    let span=high.z-base;
    set("Pelvis",z(base),z(base+span*0.24));
    set("Spine",z(base+span*0.24),z(base+span*0.64));
    set("Chest",z(base+span*0.64),z(high.z-span*0.06));
    let (ha,hb)=boxes["head"];
    let neck=Vec3::new((ha.x+hb.x)*0.5,(ha.y+hb.y)*0.5,ha.z);
    set("Neck",z(high.z-span*0.06),neck);
    set("Head",neck,neck+Vec3::Z*(hb.z-ha.z));
    for side in ["Left","Right"] {
        let part=|name:&str|boxes.get(&format!("{side}{name}").to_ascii_lowercase()).copied();
        let top=|(a,b):(Vec3,Vec3)|Vec3::new((a.x+b.x)*0.5,(a.y+b.y)*0.5,b.z);
        let bottom=|(a,b):(Vec3,Vec3)|Vec3::new((a.x+b.x)*0.5,(a.y+b.y)*0.5,a.z);
        if let Some(arm)=part("UpperArm").or_else(||part("Arm")){
            let pivot=Vec3::new(if top(arm).x>center.x{high.x}else{low.x},center.y,high.z-span*0.22);
            let elbow=part("LowerArm").map_or_else(||top(arm).lerp(bottom(arm),0.52),top);
            let wrist=part("Hand").map_or_else(||top(arm).lerp(bottom(arm),0.86),top);
            set(&format!("{side} UpperArm"),pivot,elbow);
            set(&format!("{side} Forearm"),elbow,wrist);
            set(&format!("{side} Hand"),wrist,part("Hand").map_or_else(||bottom(arm),bottom));
        }
        if let Some(leg)=part("UpperLeg").or_else(||part("Leg")){
            let knee=part("LowerLeg").map_or_else(||top(leg).lerp(bottom(leg),0.49),top);
            let ankle=part("Foot").map_or_else(||top(leg).lerp(bottom(leg),0.88),top);
            set(&format!("{side} Thigh"),top(leg),knee);
            set(&format!("{side} Shin"),knee,ankle);
            set(&format!("{side} Foot"),ankle,part("Foot").map_or_else(||bottom(leg),bottom));
        }
    }
}

pub fn prepare(objects:Vec<Object>, label:&str, mode:Mode)->R<Vec<Object>> {
    // Never replace authored animation, rigid hierarchies or skinning.
    if mode==Mode::Keep || objects.iter().any(|o|o.skin.is_some()||o.soft()||o.attach.is_some()||!o.keys.is_empty()){
        return Ok(objects);
    }
    let kind=if mode==Mode::Auto {detect(label,&objects)}else{mode};
    if kind==Mode::Keep {return Ok(objects)}
    if matches!(kind,Mode::Rigid|Mode::Flexible) {
        return super::assemble::generic(objects,kind)
    }
    let mut sc=Scene{objects,..Default::default()};
    let Some((lo,hi))=sc.bounds(&|o|!o.mesh.faces.is_empty()) else{return Ok(sc.objects)};
    let size=hi-lo;
    let valid=size.is_finite() && size.min_element()>0.0001 && size.z>0.005 &&
        sc.objects.iter().all(|o|o.mat().inverse().is_finite());
    let plausible=if kind==Mode::Human {
        size.x<=size.z*1.5 && size.y<size.z*0.8
    }else{size.y>size.z*0.65 && size.x<size.y};
    if !valid || (mode==Mode::Auto && !plausible){return Ok(sc.objects)}
    let parts:Vec<_>=sc.objects.iter().filter(|o|!o.mesh.faces.is_empty()).map(|o|o.id).collect();
    let root=*parts.iter().max_by_key(|&&id|sc.get(id).unwrap().mesh.pos.len()).unwrap();
    let mut plan=skeleton(lo,hi,kind==Mode::Animal);
    if kind==Mode::Human {
        // Sample the outermost vertices to distinguish relaxed, A and T poses.
        for (side,sign) in [("Left",1.),("Right",-1.)] {
            let mut hand=Vec3::ZERO;
            let mut count=0;
            for o in &sc.objects {
                let m=o.mat();
                for v in o.mesh.pos.iter().step_by((o.mesh.pos.len()/12000).max(1)) {
                    let p=m.transform_point3(*v);
                    if (p.x-(lo.x+hi.x)*0.5)*sign>size.x*0.447 && (0.3..0.91).contains(&((p.z-lo.z)/size.z)) {
                        hand+=p; count+=1;
                    }
                }
            }
            if count>0 {
                let tip=hand/count as f32;
                let joint=|n:&str|plan.iter().position(|b|b.name==format!("{side} {n}")).unwrap();
                let (arm,fore,palm)=(joint("UpperArm"),joint("Forearm"),joint("Hand"));
                let shoulder=plan[arm].from;
                if shoulder.distance(tip)<size.z*0.18{continue}
                let elbow=shoulder.lerp(tip,0.49)+Vec3::Y*size.y*0.04;
                let wrist=shoulder.lerp(tip,0.86);
                plan[arm].to=elbow;
                plan[fore].from=elbow;plan[fore].to=wrist;
                plan[palm].from=wrist;plan[palm].to=tip;
            }
        }
        if parts.len()>=6 {fit_segments(&sc,&mut plan);}
    }
    // Rig only this import, never neighboring objects in the current scene.
    let mut temp=Scene{objects:vec![sc.get(root).unwrap().clone()],..Default::default()};
    if let Err(e)=rig(&mut temp,root,&plan) {
        if mode==Mode::Auto {return Ok(sc.objects)}
        return Err(format!("Cannot fit a skeleton ({e}). Choose Keep original to import unchanged."));
    }
    sc.get_mut(root).unwrap().skin=temp.objects[0].skin.clone();
    sc.objects.extend(temp.objects.into_iter().skip(1));
    for &id in &parts {if id!=root {share(&mut sc,id,root)?;}}
    // Store vertex weights once on the import worker. Measure distances in world
    // space even for objects with non-uniform scaling and different local origins.
    let mut world=(*sc.get(root).unwrap().skin.as_ref().unwrap().as_ref()).clone();
    for (b,j) in world.bones.iter_mut().zip(&plan){
        b.a=j.from; b.b=j.to; b.r=j.thickness.unwrap();
    }
    let n_meshes=parts.len();
    for id in parts {
        let o=sc.get_mut(id).unwrap();
        let m=o.mat();
        let skin=Arc::make_mut(o.skin.as_mut().unwrap());
        // Keep block avatar parts rigid. A single hand should never stretch into the torso.
        let part=o.name.to_ascii_lowercase().replace([' ', '_', '-'],"");
        let rigid=plan.iter().position(|b|{
            let joint=b.name.to_ascii_lowercase().replace(' ',"")
                .replace("forearm","lowerarm").replace("thigh","upperleg").replace("shin","lowerleg");
            joint==part || (joint=="pelvis" && (part=="torso" || part=="lowertorso")) ||
                (joint=="chest" && part=="uppertorso") ||
                (joint.contains("upper") && joint.replace("upper","")==part)
        });
        skin.weights=match rigid.filter(|_|kind==Mode::Human && n_meshes>=6) {
            Some(i)=>vec![([i as u16,0,0,0],[1.,0.,0.,0.]);o.mesh.pos.len()],
            None=>o.mesh.pos.iter().map(|v|world.ties(m.transform_point3(*v))).collect(),
        };
    }
    Ok(sc.objects)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn studio_character_import(){
        let parts=crate::io::template_parts(include_bytes!("../../assets/rigs/dummy-r15.glb")).unwrap();
        let n=parts.len();
        let raw=prepare(parts.clone(),"prop",Mode::Keep).unwrap();
        assert!(raw.iter().all(|o|o.skin.is_none()));
        let animal=prepare(parts.clone(),"model",Mode::Animal).unwrap();
        assert_eq!(animal.iter().filter(|o|o.bone.is_some() && o.name.ends_with("Paw")).count(),4);
        let objects=prepare(parts,"model",Mode::Auto).unwrap();
        let sc=Scene{objects,..Default::default()};
        assert_eq!(sc.objects.len(),n+17);
        for o in &sc.objects[..n] {
            let s=o.skin.as_ref().unwrap();
            assert_eq!(s.bones.len(),17);
            assert_eq!(s.weights.len(),o.mesh.pos.len());
            assert!(s.weights.iter().all(|w|(w.1.iter().sum::<f32>()-1.).abs()<1e-4));
            assert!(s.bones.iter().all(|b|sc.get(b.id).unwrap().bone.is_some()));
        }
        let hand=sc.objects.iter().find(|o|o.name=="LeftHand").unwrap();
        let k=hand.skin.as_ref().unwrap();
        let joint=sc.get(k.bones[k.weights[0].0[0] as usize].id).unwrap();
        assert_eq!(joint.name,"Left Hand");
        assert!(joint.pos.distance(hand.pos)<0.4);
        let bytes=crate::io::imo_glb(&sc).unwrap();
        let loaded=crate::io::template_parts(&bytes).unwrap();
        let count=loaded.len();
        let saved=loaded.iter().find_map(|o|o.skin.clone()).unwrap();
        let restored=prepare(loaded,"dog",Mode::Animal).unwrap();
        assert_eq!(restored.len(),count);
        assert!(restored.iter().any(|o|o.skin.as_ref()==Some(&saved)));
        let dummy=crate::io::dummy().unwrap();
        assert!(dummy.iter().any(|o|o.skin.as_ref().is_some_and(|s|s.bones.len()==17)));
    }
}
