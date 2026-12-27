//! Shared43DAA0/code12 response. Body and following row keep their distinct
//! canonical owners; no Prop pose/alarm is substituted for the adjacent row.
use super::{Prop,breakable_panel_response::Services};
use fighting_force_pc_core::{pc_vehicle_body_40 as forty,pc_vehicle_body_breakout as breakout,
    pc_vehicle_body_hit as regular,pc_vehicle_body_transition as transition};
pub(super) fn hit(prop:&mut Prop,point:[i32;4],mut actor:Option<(i16,&mut i16)>,s:Services<'_>)->Result<i32,String>{
    if prop.collision_code!=12{return Err("vehicle body response requires live code12".into())}
    let pair=prop.vehicle_body.as_mut().ok_or("code12 lacks its canonical following scene row")?;
    let raw=(prop.health-1)as i16;
    if raw<0{
        let input=forty::Vehicle40FinalInput{collision_code:12,model:prop.model_id,hits_minus_one:raw,
            effect_position:pair.following_position,hit_y:point[1],stop_sound_channel:pair.following_sound_channel,attacker_present:actor.is_some()};
        let plan=forty::final_body(input)?;
        if let Some((_,bonus))=actor.as_mut(){**bonus=bonus.wrapping_add(1);}
        prop.collision_code=plan.collision_code as i8;prop.model_id=plan.model;
        pair.body_vertical_speed=plan.object_field_20;prop.impact_ticks=plan.object_field_16;
        pair.following_model=plan.object_field_24;
        s.sounds.stop(i32::from(plan.stop_sound_channel));
        s.sounds.push(plan.sound.id,plan.sound.volume,plan.sound.pitch);
        s.effects.vehicle_body_final(s.exe,input,s.combat)?;
        s.run.prop_effect_frames=plan.timer_global;s.run.prop_shake=plan.effect_global;
        return Ok(plan.return_code)
    }
    //These external calls precede all model-specific counter writes in43DAA0.
    s.items.spawn_impact_flash(0x361,[point[0],point[1],point[2]],s.camera)?;
    for _ in 0..8{s.effects.prop_hit_particle([point[0],point[1],point[2]],actor.as_ref().map_or(0,|a|a.0),s.combat)?;}
    let sound=if point[3]==0{(0x22,0xff)}else{(0x17,0xc0)};
    s.sounds.push(sound.0,sound.1,0x1800);
    let side=s.run.last_object_contact_side;
    let (model,counter,pitch,roll)=if prop.model_id==0x40{
        let plan=forty::impact_40(forty::Vehicle40ImpactInput{collision_code:12,model:prop.model_id,hits_minus_one:raw,
            point_kind:point[3],attacker_heading:actor.as_ref().map_or(0,|a|a.0)})?;
        s.run.last_object_contact_side=plan.side_after;
        (plan.model,plan.hits_minus_one,None,None)
    }else if prop.model_id==0x3f{
        let input=breakout::VehicleBreakoutInput{collision_code:12,model:prop.model_id,hits_minus_one:raw,side,
            point_kind:point[3],attacker_present:actor.is_some()};
        if raw==0{
            let plan=breakout::breakout_hit(input)?;
            //Commit before sound/part allocation. Following+0 is body+24.
            prop.model_id=plan.model;prop.health=i32::from(plan.hits_minus_one)+1;
            if let Some(value)=plan.pitch_target{prop.impact_ticks=value;}if let Some(value)=plan.roll_target{prop.smoke_ticks=value;}
            if let Some((_,bonus))=actor.as_mut(){**bonus=bonus.wrapping_add(plan.attacker_hit_count_delta);}
            pair.following_model=plan.object_field_24;
            s.sounds.push(plan.sounds[1].id,plan.sounds[1].volume,plan.sounds[1].pitch);
            for part in breakout::breakout_items(s.exe,pair.following_position[0],pair.following_position[2],prop.source_heading)?{
                if let Some(slot)=s.items.spawn_loose_part(part.model,part.position,part.heading)?{
                    if let Some(source)=s.items.slots[slot].source_spawn.as_mut(){source.field_12=Some(part.field_12);}
                }
            }
            return Ok(2)
        }
        let plan=breakout::nonterminal_model_3f_hit(input)?;
        (plan.model,plan.hits_minus_one,plan.pitch_target,plan.roll_target)
    }else if raw==0{
        let plan=transition::first_transition(transition::VehicleFirstTransitionInput{model:prop.model_id,hits_minus_one:raw,side,point_kind:point[3]})?;
        prop.model_id=plan.model;prop.health=i32::from(plan.hits_minus_one)+1;
        if let Some(value)=plan.pitch_target{prop.impact_ticks=value;}if let Some(value)=plan.roll_target{prop.smoke_ticks=value;}
        s.sounds.push(plan.sounds[1].id,plan.sounds[1].volume,plan.sounds[1].pitch);
        s.effects.vehicle_body_transition(s.exe,[prop.source_position.x,prop.source_position.z],prop.source_heading,s.combat)?;
        return Ok(2)
    }else{
        let plan=regular::nonterminal_hit(regular::VehicleBodyHitInput{collision_code:12,hits_minus_one:raw,
            object_model:prop.model_id,side,point_kind:point[3],attacker_heading:actor.as_ref().map_or(0,|a|a.0)})?;
        (prop.model_id,plan.hits_minus_one,plan.pitch_target,plan.roll_target)
    };
    prop.model_id=model;prop.health=i32::from(counter)+1;
    if let Some(value)=pitch{prop.impact_ticks=value;}if let Some(value)=roll{prop.smoke_ticks=value;}
    Ok(2)
}
