// Selection-based rigging for models made in the editor or by an assistant.
use super::*;
use super::character::{prepare,Mode};
use std::collections::HashSet;

fn section(name:String,parent:Option<String>,from:Vec3,to:Vec3,r:f32)->BoneIn{
    BoneIn{name,parent,from,to,thickness:Some(r.max(0.0001))}
}

fn chain(lo:Vec3,hi:Vec3,objects:&[Object])->Vec<BoneIn>{
    let d=hi-lo;
    let axis=if d.z>=d.x.max(d.y){Vec3::Z}else if d.x>=d.y{Vec3::X}else{Vec3::Y};
    let start=(lo+hi-axis*d)*0.5;
    let stride=axis*d/6.;
    // Fit intermediate joints to the local cross-section of bent meshes.
    let mut bounds=[(Vec3::splat(f32::INFINITY),Vec3::splat(f32::NEG_INFINITY));7];
    for o in objects {
        let mat=o.mat();
        for v in &o.mesh.pos{
            let p=mat.transform_point3(*v);
            let index=((p-start).dot(axis)/stride.length()).round().clamp(0.,6.) as usize;
            let b=&mut bounds[index];
            b.0=b.0.min(p);b.1=b.1.max(p);
        }
    }
    let joint=|i:usize|{
        let p=start+stride*i as f32;
        let (a,b)=bounds[i];
        if a.is_finite(){p+((a+b)*0.5-p)*(Vec3::ONE-axis)}else{p}
    };
    let mut plan=Vec::new();
    for i in 0..6 {
        let p=joint(i);
        plan.push(section(format!("Segment {}",i+1),(i>0).then(||format!("Segment {i}")),p,joint(i+1),stride.length()*0.55));
    }
    plan
}

#[derive(Clone,Copy)]
struct Bounds(Vec3,Vec3);
impl Bounds {
    fn center(self)->Vec3{(self.0+self.1)*0.5}
    fn size(self)->f32{(self.1-self.0).length()}
    fn near(self,p:Vec3)->Vec3{p.clamp(self.0,self.1)}
}

// One rigid group per separate part. For a joined mesh, find connected islands.
fn pieces(objects:&[Object])->R<(Vec<Bounds>,Vec<Vec<usize>>)>{
    let mut bounds=Vec::<Bounds>::new();
    let mut groups=Vec::new();
    for o in objects {
        let mat=o.mat();
        let mut ids=vec![bounds.len();o.mesh.pos.len()];
        if objects.len()==1{
            fn root(parent:&mut [usize],mut i:usize)->usize{
                while parent[i]!=i{parent[i]=parent[parent[i]];i=parent[i];}
                i
            }
            let mut parent:Vec<_>=(0..ids.len()).collect();
            for [a,b] in o.mesh.edges(){
                let x=root(&mut parent,a as usize);
                let y=root(&mut parent,b as usize);
                parent[x]=y;
            }
            let mut index=HashMap::new();
            for (i,id) in ids.iter_mut().enumerate(){
                let n=index.len();
                *id=*index.entry(root(&mut parent,i)).or_insert(n);
            }
        }
        for (&id,v) in ids.iter().zip(&o.mesh.pos){
            if id>=80{return Err("Rigid parts supports 80 pieces per rig. Select a smaller assembly or use Flexible.".into())}
            let p=mat.transform_point3(*v);
            if id==bounds.len(){bounds.push(Bounds(p,p));}
            let b=&mut bounds[id]; b.0=b.0.min(p); b.1=b.1.max(p);
        }
        groups.push(ids);
    }
    Ok((bounds,groups))
}

fn mechanical(o:&[Object])->R<(Vec<BoneIn>,Vec<Vec<usize>>)>{
    let (bounds,mut groups)=pieces(o)?;
    if bounds.len()<2{return Err("One connected mesh. Choose Humanoid, Four legs or Flexible, or separate the moving parts first.".into())}
    // Build outward from the biggest piece. A small center-distance tie break
    // prefers nearby hinges when several bounding boxes touch.
    let start=(0..bounds.len()).max_by(|&a,&b|bounds[a].size().total_cmp(&bounds[b].size())).unwrap();
    let scale=bounds[start].size().max(0.01);
    let mut used=vec![None;bounds.len()];
    let mut plan:Vec<BoneIn>=vec![];
    while plan.len()<bounds.len(){
        let mut next=start;
        let mut parent=None;
        let mut best=f32::INFINITY;
        for (i,a) in bounds.iter().enumerate().filter(|(i,_)|used[*i].is_none()){
            for (j,b) in bounds.iter().enumerate().filter(|(j,_)|used[*j].is_some()){
                let gap=(a.0-b.1).max(b.0-a.1).max(Vec3::ZERO).length();
                let cost=gap+0.05*a.center().distance(b.center());
                if cost<best{best=cost;next=i;parent=Some(j);}
            }
        }
        let b=bounds[next];
        let pivot=parent.map_or(b.center(),|i|{
            let a=bounds[i];
            (b.near(a.center())+a.near(b.center()))*0.5
        });
        let tip=if pivot.distance(b.center())<0.0002{pivot+Vec3::Z*scale.max(0.01)*0.08}else{b.center()};
        let link=parent.map(|i|plan[used[i].unwrap_or(0usize)].name.clone());
        used[next]=Some(plan.len());
        let label=if o.len()>1{o[next].name.as_str()}else{"Part"};
        plan.push(section(format!("Joint {} {label}",plan.len()+1),link,pivot,tip,b.size()*0.2));
    }
    for g in &mut groups{for i in g{*i=used[*i].unwrap();}}
    Ok((plan,groups))
}

pub(super) fn generic(objects:Vec<Object>,kind:Mode)->R<Vec<Object>>{
    let mut s=Scene{objects,..Default::default()};
    let (lo,hi)=s.bounds(&|_|true).ok_or("No geometry selected")?;
    if !(hi-lo).is_finite() || (hi-lo).max_element()<0.002{return Err("Increase the size of this model before rigging".into())}
    let n=s.objects.len();
    let (plan,groups)=if kind==Mode::Rigid{mechanical(&s.objects)?}else{(chain(lo,hi,&s.objects),Vec::new())};
    let root=if kind==Mode::Rigid && n>1 {groups.iter().position(|g|g.first()==Some(&0)).unwrap_or(0)}else{0};
    let root_id=s.objects[root].id;
    let mut temp=Scene{objects:vec![s.objects[root].clone()],..Default::default()};
    rig(&mut temp,root_id,&plan)?;
    let mut world=temp.objects[0].skin.as_ref().unwrap().as_ref().clone();
    for (b,j) in world.bones.iter_mut().zip(&plan){b.a=j.from;b.b=j.to;b.r=j.thickness.unwrap();}
    for (i,o) in s.objects.iter_mut().enumerate(){
        let mat=o.mat();
        let inv=mat.inverse();
        if !inv.is_finite(){return Err("Check for zero scale on a selected part".into())}
        let mut k=world.clone();
        for b in &mut k.bones {
            b.a=inv.transform_point3(b.a);b.b=inv.transform_point3(b.b);b.r/=o.even().max(1e-6);
        }
        k.weights=if kind==Mode::Rigid {
            groups[i].iter().map(|j|([*j as u16,0,0,0],[1.,0.,0.,0.])).collect()
        }else{o.mesh.pos.iter().map(|v|world.ties(mat.transform_point3(*v))).collect()};
        o.skin=Some(Arc::new(k));
        if i!=root{o.attach=Some(root_id);}
    }
    s.objects.extend(temp.objects.into_iter().skip(1));
    Ok(s.objects)
}

pub fn selection(sc:&mut Scene,ids:&[u64],mode:Mode)->R<(u64,usize)>{
    let ids:HashSet<_>=ids.iter().copied().collect();
    if ids.is_empty(){return Err("Select one model or its parts first".into())}
    let mut parts=Vec::new();
    for o in sc.objects.iter().filter(|o|ids.contains(&o.id)){
        if o.soft() || o.locked || o.mesh.faces.is_empty(){return Err("Select only unlocked mesh parts".into())}
        if o.skin.is_some() || o.attach.is_some() || !o.keys.is_empty(){
            return Err("Existing rig, attachments or keys detected. Kept them unchanged.".into())
        }
        if o.mods.iter().any(|m|m.on){return Err("Apply the active modifiers first so the weights match the final mesh".into())}
        parts.push(o.clone());
    }
    if parts.len()!=ids.len(){return Err("The selection changed. Select the model again.".into())}
    let mut fitted=prepare(parts,"",mode)?;
    let root=fitted.iter().find(|o|o.skin.is_some()&&o.attach.is_none()).ok_or("No rig fitted. Choose a different preset or check the model scale.")?.id;
    let count=fitted.len()-ids.len();
    if sc.objects.len()+count>5000{return Err("Not enough space in this scene for the bones".into())}
    for mut o in fitted.drain(..){
        let id=o.id;
        if ids.contains(&id){*sc.get_mut(id).unwrap()=o;}else{
            o.name=sc.unique_name(&o.name);
            sc.objects.push(o);
        }
    }
    Ok((root,count))
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::editor::Editor;
    use serde_json::json;
    #[test]
    fn studio_editor_rig(){
        let mut ed=Editor::new(Scene::default());
        let add=|name:&str,x:f32|json!({"op":"add","shape":"Cube","name":name,"position":[x,0,1]});
        crate::agent::run(&mut ed,"build",&json!({"look":false,"steps":[add("Body",0.),add("Arm",2.),add("Tool",4.),add("Floor",9.)]})).unwrap();
        let req=json!({"look":false,"steps":[{"op":"auto_rig","preset":"rigid","targets":["Body","Arm","Tool"]}]});
        crate::agent::run(&mut ed,"build",&req).unwrap();
        assert_eq!(ed.scene.objects.len(),7);
        assert!(ed.scene.objects[3].skin.is_none());
        for o in &ed.scene.objects[..3]{
            let k=o.skin.as_ref().unwrap();
            assert_eq!(k.bones.len(),3);
            assert!(k.weights.iter().all(|w|w.1[0]==1. && w.0[0]==k.weights[0].0[0]));
        }
        assert!(crate::agent::run(&mut ed,"build",&req).is_err());
        ed.undo();
        assert_eq!(ed.scene.objects.len(),4);
        let id=ed.scene.objects[0].id;
        assert_eq!(selection(&mut ed.scene,&[id],Mode::Flexible).unwrap().1,6);
        assert!(ed.scene.objects[0].skin.is_some());
    }
}
