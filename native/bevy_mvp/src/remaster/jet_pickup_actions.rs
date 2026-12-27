//! Source ordinary pickup commits over the existing item pool and hand links.
use super::*;
use super::jet_native_controller::{JetGroundActor,JetFrameServices};

pub(super) fn complete(a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<i32,String>{
    let action=a.playback.action();
    let followup=match action{0x76=>0x77,0x79=>0x7a,0x7b=>0x7c,0x7e=>0x7f,
        _=>return Err("Jet pickup callback received another raw action".into())};
    if let Some(EnemyTarget::Item(slot))=a.brain.target {
        let item=s.items.slots.get_mut(slot).ok_or("Jet pickup target outside source item pool")?;
        //4345E0/4347E0/4346E0 test the source height/sentinel word only.
        //A target's item model/type is not re-filtered at this callback.
        if item.source_state()==0 {
            if action==0x7e{a.equipment.left=Some(slot);}else{a.equipment.right=Some(slot);}
            if action==0x79 {item.change_model(match item.model_id{0x20a=>0x20b,0x20c=>0x20d,v=>v});}
            item.mark_acquired();
        }
    }
    Ok(followup)
}

pub(super) fn right_is_pistol(a:&JetGroundActor<'_>,s:&JetFrameServices<'_,'_>)->Result<bool,String>{
    let Some(slot)=a.equipment.right else{return Ok(false)};
    let item=s.items.slots.get(slot).ok_or("Jet pickup right alias outside source pool")?;
    Ok((0x1f3..0x1f8).contains(&item.model_id))
}

