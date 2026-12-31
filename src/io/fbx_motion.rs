// FBX 7.4 skin clusters share one parented set of joint models per skeleton.
// Keep the mesh control point order. FBX polygon corners index these points.
use super::*;
use crate::anim::{posed,Pose};
use std::collections::HashSet;
const TICKS:i64=46_186_158_000;
type Channels=[Vec3;3];
const PROPS:[&str;3]=["Lcl Translation","Lcl Rotation","Lcl Scaling"];
const AXES:[&str;3]=["d|X","d|Y","d|Z"];
fn matrix(m:Mat4,k:f32)->Mat4 {
    Mat4::from_scale(Vec3::splat(k))*to_z().inverse()*m*to_z()
}
fn array(m:Mat4)->P<'static> {
    P::Da(m.to_cols_array().into_iter().map(f64::from).collect())
}
fn channels(m:Mat4)->Channels{
    let (s,q,p)=m.to_scale_rotation_translation();
    let (z,y,x)=q.normalize().to_euler(glam::EulerRot::ZYX);
    [p,Vec3::new(x,y,z)*(180./std::f32::consts::PI),s]
}
fn unwrap_rotation(v:Vec3,prev:Vec3)->Vec3{
    let near=|a:Vec3|a+((prev-a)/360.).round()*360.;
    let a=near(v);
    let b=near(Vec3::new(v.x+180.,180.-v.y,v.z+180.));
    if b.distance_squared(prev)<a.distance_squared(prev){b}else{a}
}
fn pose(o:&Object,values:&HashMap<u64,Pose>)->Mat4{
    values.get(&o.id).map_or_else(||o.mat(),|p|Mat4::from_scale_rotation_translation(p.scale,p.rot,p.pos))
}
fn next(id:&mut i64)->i64{let n=*id;*id+=1;n}
fn time(f:u32)->i64{f as i64*TICKS/60}
fn property(b:&mut Fb,key:&str,t:&str,v:P<'_>){
    b.leaf("P",&[P::S(key),P::S(t),P::S(""),P::S("A"),v]);
}
struct Cluster {joint:u64,bind:Mat4,points:Vec<i32>,weights:Vec<f64>}
struct Track {target:u64, samples:Vec<Channels>}
pub(super) struct Motion<'a>{
    pub(super) bones:Vec<&'a Object>,skins:Vec<(u64,Vec<Cluster>)>,
    rest:HashMap<u64,Mat4>,tracks:Vec<Track>,frames:Vec<u32>,
}
impl<'a> Motion<'a>{
    pub(super) fn prepare(scene:&'a Scene,items:&[Item<'a>],k:f32)->Res<Self>{
        if !(k.is_finite() && k>0.){return Err("Check the FBX scale".into())}
        let mut needed=HashSet::new();
        let mut skins=vec![];
        let mut rest=HashMap::new();
        for i in items{
            let mesh=matrix(i.o.mat(),k);
            rest.insert(i.o.id,mesh);
            let Some(skin)=&i.o.skin else{continue};
            if skin.bones.is_empty() || (!skin.bind.is_empty() && skin.bind.len()!=skin.bones.len()){
                return Err(format!("{} has incomplete bind data",i.o.name))
            }
            let mut clusters=vec![];
            for (j,bone) in skin.bones.iter().enumerate(){
                let joint=scene.get(bone.id).filter(|o|o.bone.is_some()).ok_or("A skin joint is missing")?;
                let mut ancestor=Some(joint);
                while let Some(a)=ancestor {
                    if !needed.insert(a.id){break}
                    ancestor=a.attach.and_then(|id|scene.get(id)).filter(|p|p.bone.is_some());
                }
                let bind=matrix(skin.bind.get(j).copied().unwrap_or_else(||joint.mat().inverse()*i.o.mat()),1.);
                let link=mesh*bind.inverse();
                if !link.is_finite(){return Err(format!("Invalid joint transform for {}",joint.name))}
                rest.insert(bone.id,link);
                clusters.push(Cluster{joint:bone.id,bind,points:vec![],weights:vec![]});
            }
            for (v,(ids,weights)) in skin.weigh(&i.m).into_iter().enumerate(){
                let sum:f32=weights.iter().sum();
                if !sum.is_finite() || sum<=0. || weights.iter().any(|w|*w<0.){
                    return Err(format!("{} has unweighted or invalid vertices",i.o.name))
                }
                for (id,w) in ids.into_iter().zip(weights){
                    if w==0.{continue}
                    let c=clusters.get_mut(id as usize).ok_or("Missing weight joint")?;
                    if c.points.last()==Some(&(v as i32)){*c.weights.last_mut().unwrap()+=(w/sum) as f64;}
                    else{c.points.push(v as i32);c.weights.push((w/sum) as f64);}
                }
            }
            skins.push((i.o.id,clusters));
        }
        let bones:Vec<_>=scene.objects.iter().filter(|o|needed.contains(&o.id)).collect();
        for bone in &bones {rest.entry(bone.id).or_insert_with(||matrix(bone.mat(),k));}
        let mut tracks=vec![];
        let mut frames=vec![];
        let mut keys=vec![];
        let mut moving=vec![];
        for o in items.iter().map(|i|i.o).chain(bones.iter().copied()){
            let mut ancestor=Some(o);
            let mut seen=HashSet::new();
            let mut changes=false;
            while let Some(a)=ancestor{
                if !seen.insert(a.id){return Err("Circular rig hierarchy".into())}
                if !a.keys.is_empty(){changes=true;keys.extend(a.keys.iter().map(|key|key.f));}
                ancestor=a.attach.and_then(|id|scene.get(id));
            }
            if changes{moving.push(o);}
        }
        if !moving.is_empty(){
            let end=scene.clip.length.max(1);
            // Bound baking on small devices; always retain authored key times.
            let step=2u32.max(end.saturating_mul(moving.len() as u32).div_ceil(500_000));
            frames.extend((0..=end).step_by(step as usize));
            frames.extend(keys.into_iter().filter(|f|*f<=end));
            frames.push(end);
            frames.sort_unstable();frames.dedup();
            if frames.len().saturating_mul(moving.len())>1_000_000{return Err("Split this long animation into shorter FBX clips".into())}
            for o in &moving {tracks.push(Track{target:o.id,samples:Vec::with_capacity(frames.len())});}
            for &frame in &frames{
                let values=posed(scene,frame as f32,&Default::default());
                for (o,track) in moving.iter().zip(&mut tracks){
                    let mut m=matrix(pose(o,&values),k);
                    if let Some(p)=o.attach.filter(|id|needed.contains(id)&&o.bone.is_some()).and_then(|id|scene.get(id)){
                        m=matrix(pose(p,&values),k).inverse()*m;
                    }
                    let mut v=channels(m);
                    if !v.iter().all(|a|a.is_finite()){return Err(format!("Invalid motion on {}",o.name))}
                    if let Some(old)=track.samples.last(){v[1]=unwrap_rotation(v[1],old[1]);}
                    track.samples.push(v);
                }
            }
        }
        Ok(Self{bones,skins,rest,tracks,frames})
    }
    pub(super) fn counts(&self)->[(&'static str,usize);7]{
        let n=self.tracks.len();
        [("NodeAttribute",self.bones.len()),("Deformer",self.skins.iter().map(|(_,c)|c.len()+1).sum()),
         ("Pose",usize::from(!self.skins.is_empty())),("AnimationStack",usize::from(n>0)),
         ("AnimationLayer",usize::from(n>0)),("AnimationCurveNode",n*3),("AnimationCurve",n*9)]
    }
    pub(super) fn emit(&self,b:&mut Fb,id:&mut i64,links:&mut Vec<(i64,i64)>,ops:&mut Vec<(i64,i64,&'static str)>,models:&mut HashMap<u64,i64>,geo:&HashMap<u64,i64>){
        for o in &self.bones{models.insert(o.id,next(id));}
        for o in &self.bones{
            let m=models[&o.id];
            let parent=o.attach.filter(|p|models.contains_key(p)&&!geo.contains_key(p));
            links.push((m,parent.map_or(0,|p|models[&p])));
            let local=parent.map_or(self.rest[&o.id],|p|self.rest[&p].inverse()*self.rest[&o.id]);
            b.node("Model",&[P::L(m),P::S(&format!("{}\0\x01Model",o.name)),P::S("LimbNode")],|b|{
                b.leaf("Version",&[P::I(232)]);
                b.p70(|b|{for (prop,v) in PROPS.into_iter().zip(channels(local)){b.v3(prop,prop,v);} b.int("InheritType",1);});
            },true);
            let a=next(id);
            links.push((a,m));
            b.node("NodeAttribute",&[P::L(a),P::S("\0\x01NodeAttribute"),P::S("LimbNode")],|b|{
                b.leaf("TypeFlags",&[P::S("Skeleton")]);
                b.p70(|b|property(b,"Size","double",P::D(o.bone.unwrap().length() as f64)));
            },true);
        }
        for (mesh,clusters) in &self.skins{
            let skin=next(id);
            links.push((skin,geo[mesh]));
            b.node("Deformer",&[P::L(skin),P::S("\0\x01Deformer"),P::S("Skin")],|b|{
                b.leaf("Version",&[P::I(101)]);b.leaf("SkinningType",&[P::S("Linear")]);
            },true);
            for c in clusters{
                let sub=next(id);
                links.extend([(sub,skin),(models[&c.joint],sub)]);
                b.node("Deformer",&[P::L(sub),P::S("\0\x01SubDeformer"),P::S("Cluster")],|b|{
                    b.leaf("Version",&[P::I(100)]);
                    b.leaf("Indexes",&[P::Ia(c.points.clone())]);
                    b.leaf("Weights",&[P::Da(c.weights.clone())]);
                    b.leaf("Transform",&[array(c.bind)]);
                    b.leaf("TransformLink",&[array(self.rest[&c.joint])]);
                },true);
            }
        }
        if !self.skins.is_empty(){
            b.node("Pose",&[P::L(next(id)),P::S("BindPose\0\x01Pose"),P::S("BindPose")],|b|{
                b.leaf("Type",&[P::S("BindPose")]);b.leaf("Version",&[P::I(100)]);
                b.leaf("NbPoseNodes",&[P::I(self.rest.len() as i32)]);
                let mut order:Vec<_>=self.rest.keys().collect();order.sort_unstable();
                for key in order{b.node("PoseNode",&[],|b|{
                    b.leaf("Node",&[P::L(models[key])]);b.leaf("Matrix",&[array(self.rest[key])]);
                },true);}
            },true);
        }
        if self.tracks.is_empty(){return}
        let stack=next(id);let layer=next(id);
        let stop=time(*self.frames.last().unwrap());
        b.node("AnimationStack",&[P::L(stack),P::S("Timeline\0\x01AnimStack"),P::S("")],|b|{
            b.p70(|b|for (n,t) in [("LocalStart",0),("LocalStop",stop),("ReferenceStart",0),("ReferenceStop",stop)]{property(b,n,"KTime",P::L(t));});
        },true);
        b.leaf("AnimationLayer",&[P::L(layer),P::S("Base\0\x01AnimLayer"),P::S("")]);
        links.push((layer,stack));
        for track in &self.tracks{
            for (j,label) in ["T","R","S"].into_iter().enumerate(){
                let node=next(id);
                links.push((node,layer));ops.push((node,models[&track.target],PROPS[j]));
                b.node("AnimationCurveNode",&[P::L(node),P::S(&format!("{label}\0\x01AnimCurveNode")),P::S("")],|b|{
                    b.p70(|b|for (a,axis) in AXES.into_iter().enumerate(){property(b,axis,"Number",P::D(track.samples[0][j][a] as f64));});
                },true);
                for (a,axis) in AXES.into_iter().enumerate(){
                    let curve=next(id);ops.push((curve,node,axis));
                    b.node("AnimationCurve",&[P::L(curve),P::S("\0\x01AnimCurve"),P::S("")],|b|{
                        b.leaf("Default",&[P::D(track.samples[0][j][a] as f64)]);
                        b.leaf("KeyVer",&[P::I(4008)]);
                        b.leaf("KeyTime",&[P::La(self.frames.iter().copied().map(time).collect())]);
                        b.leaf("KeyValueFloat",&[P::Fa(track.samples.iter().map(|s|s[j][a]).collect())]);
                        b.leaf("KeyAttrFlags",&[P::Ia(vec![4])]);
                        b.leaf("KeyAttrDataFloat",&[P::Fa(vec![0.;4])]);
                        b.leaf("KeyAttrRefCount",&[P::Ia(vec![self.frames.len() as i32])]);
                    },true);
                }
            }
        }
    }
}

#[test]
fn studio_rigged_fbx(){
    use crate::{anim::Key,rig::{assemble,character::Mode}};
    let mut sc=Scene::default();
    let mut ids=vec![];
    for (name,x,size) in [("Base",0.,2.),("Arm",1.5,1.)]{
        let mut o=Object::new(name,build(Prim::Cube,&PrimOpts{size:Vec3::splat(size),..Prim::Cube.defaults()}));
        o.pos=Vec3::new(x,0.,1.);
        ids.push(o.id);
        sc.objects.push(o);
    }
    let (_,n)=assemble::selection(&mut sc,&ids,Mode::Rigid).unwrap();
    assert_eq!(n,2);
    let tip=sc.objects[0].skin.as_ref().unwrap().bones[1].id;
    sc.get_mut(tip).unwrap().keys=vec![Key::default(),Key{f:60,rot:Quat::from_rotation_y(1.1),..Default::default()}];
    sc.clip.length=60;
    let dir=std::env::var_os("RU_FBX_TEST_DIR").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let path=dir.join("ruforma-robot.fbx");
    let opts=ExportOpts{only:Some(vec![tip]),..Default::default()};
    export(&sc,&path,Fmt::Fbx,&opts).unwrap();
    let doc=ufbx::load_file(path.to_str().unwrap(),ufbx::LoadOpts::default()).map_err(|e|e.description.to_string()).unwrap();
    assert_eq!(doc.meshes.len(),2);
    assert_eq!(doc.bones.len(),2);
    assert_eq!(doc.anim_stacks.len(),1);
    for mesh in doc.meshes.iter() {
        assert_eq!(mesh.skin_deformers.len(),1);
        assert_eq!(mesh.skin_deformers[0].clusters.len(),2);
        assert!(mesh.skin_deformers[0].vertices.iter().all(|v|v.num_weights>0));
    }
    assert!(export(&sc,&path.with_extension("rbxm"),Fmt::Rbxm,&opts).is_err());
    if std::env::var_os("RU_FBX_TEST_DIR").is_none(){let _=std::fs::remove_file(path);}
}
