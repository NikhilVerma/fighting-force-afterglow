//! Expanded static-slot provenance at Stage11's431BA0 boundary.
//! This supplies identity/order only: existing pc_stage_initial_state owns
//! the verified69 complete rows and64-item initialization. No RNG is consumed.
use crate::{pc_level_data,pc_ordered_stage_map::{ObjectOrigin,GeneratedBy},pc_stage_initial_state};

pub fn load(exe:&[u8],mpd:&[u8])->Result<Vec<ObjectOrigin>,String>{
    let map=pc_level_data::stage11_map(exe,mpd)?;
    let mut origins=Vec::new();
    for placement in map.objects{
        if pc_stage_initial_state::is_initial_free_item_model(placement.model_id){continue}
        let parent=origins.len();
        origins.push(ObjectOrigin{mpd_offset:placement.mpd_offset,generated_by:GeneratedBy::Placement,parent_slot:None});
        //411DC0 receives the FIRST FREE row after the base.398 rewrites that
        //base and emits two following pieces; parked cars emit one wheel row.
        let children=match placement.model_id{
            0x398=>2,0x5e|0x5f|0x6c|0x6d=>1,
            //Other append branches are real PC behaviors, but are not part
            //of this baseline adapter. Reject a modified map rather than
            //silently lose its children (411DC0/4065F0/41C330).
            0x3e|0x85|0x297|0xd3|0x2d0|0x310|0x18e|0x1ad|0x1af|0x10c|0x2b8=>
                return Err(format!("Stage11 provenance requires another initializer adapter for model{:#x}",placement.model_id)),
            _=>0,
        };
        for _ in 0..children{origins.push(ObjectOrigin{mpd_offset:placement.mpd_offset,
            generated_by:GeneratedBy::SimpleChild00411dc0,parent_slot:Some(parent)});}
    }
    Ok(origins)
}

///411DC0's parked-car wheel member is exactly the next row. The398
///pieces share a placement origin but are independent bodies, not wheels.
pub fn wheel_pairs(exe:&[u8],mpd:&[u8])->Result<Vec<(usize,usize)>,String>{
    let map=pc_level_data::stage11_map(exe,mpd)?;let origins=load(exe,mpd)?;let mut pairs=Vec::new();
    for (child,origin) in origins.iter().enumerate(){
        let Some(parent)=origin.parent_slot else{continue};
        let placement=map.objects.iter().find(|p|p.mpd_offset==origin.mpd_offset).ok_or("wheel origin placement absent")?;
        if matches!(placement.model_id,0x5e|0x5f|0x6c|0x6d){
            if child!=parent+1{return Err("parked wheel is not the source following row".into())}
            pairs.push((parent,child));
        }
    }Ok(pairs)
}

///Immutable initializer model identity, for binding collision records to the
///same full static-slot sequence. No geometry, item rotation or RNG is needed.
pub fn models(exe:&[u8],mpd:&[u8])->Result<Vec<i32>,String>{
    let map=pc_level_data::stage11_map(exe,mpd)?;
    load(exe,mpd)?.iter().map(|origin|{
        let source=map.objects.iter().find(|p|p.mpd_offset==origin.mpd_offset).ok_or("scene origin placement missing")?.model_id;
        if source==0x398{Ok(0x4f)}
        else if origin.parent_slot.is_some(){
            if matches!(source,0x5e|0x5f|0x6c|0x6d){Ok(0x5d)}else{Err("unclassified initialized child model".into())}
        }else{Ok(i32::from(source))}
    }).collect()
}

///Complete source scene rows after431BA0's model-relative height pass.
///Static-only loader: no fabricated item pool or random rotation inputs.
pub fn initialized_rows(exe:&[u8],mpd:&[u8])->Result<Vec<crate::pc_scene_static_initializer::SourceSceneObject>,String>{
    use crate::pc_scene_static_initializer::{SourceSceneObject,SourcePosition,ObjectOrientation,InitializerFields};
    let origins=load(exe,mpd)?;
    let objects=pc_stage_initial_state::load_stage11_static_objects(exe,mpd)?;
    if objects.len()!=origins.len(){return Err("Stage11 initialized row/provenance lengths differ".into())}
    objects.into_iter().zip(origins).map(|(object,origin)|{
        if object.source_mpd_offset!=origin.mpd_offset{return Err("Stage11 static row/provenance placement differs".into())}
        let y=if matches!(object.id,0x1d9..=0x1db){object.y_fixed}else{
            crate::pc_model_initial_height::PC_INITIAL_HEIGHTS.height(object.id as i16)
                .ok_or("Stage11 initial model height is outside initialized table")?.fixed_16_16()
        };
        Ok(SourceSceneObject{model_id:object.id,position:SourcePosition{x:object.x_fixed,y,z:object.z_fixed},
            orientation:ObjectOrientation{yaw:object.heading as u16,pitch:0,roll:0},initializer:InitializerFields::default()})
    }).collect()
}
