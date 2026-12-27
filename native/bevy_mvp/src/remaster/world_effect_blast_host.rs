//! Scheduled actor-owned BLAST2 object contact. The effect uses the same
//! live props, actor mask, item/effect pools and RNG as ordinary contacts.
use super::*;
use super::super::object_contact;
use bevy::ecs::system::SystemParam;
use fighting_force_pc_core::pc_owned_blast;

#[derive(SystemParam)]
pub(crate) struct BlastContext<'w,'s> {
    collision: ResMut<'w,WorldCollision>,
    sequence: Option<ResMut<'w,crate::scripted_object_runtime::SequenceObjects>>,
    run: ResMut<'w,StageRun>,
    stage: Res<'w,StageBlueprint>,
    camera: Res<'w,CameraHeading>,
    items: ResMut<'w,WorldItems>,
    sounds: ResMut<'w,SoundCueQueue>,
    owners: ParamSet<'w,'s,(
        Query<'w,'s,(&'static ActorSlot,&'static Body,Option<&'static PlayerHeading>,Option<&'static EnemyBrain>,&'static mut Fighter,&'static mut crate::actor_contact_history::ActorContactHistory)>,
        super::effect_projectile_context::EffectProjectileContext<'w,'s>,
    )>,
    art:Option<Res<'w,CharacterAssets>>,rules:Option<Res<'w,DamageRules>>,dev:Option<Res<'w,DevStart>>,
    grapple:Option<ResMut<'w,player_grapple::PlayerGrapple>>,
    grab:Option<ResMut<'w,enemy_grab::EnemyGrab>>,target:Option<ResMut<'w, crate::game::PlayerTargetSelections>>,
    commands:Commands<'w,'s>,
    props: Query<'w,'s,&'static mut Prop>,
}
impl BlastContext<'_,'_> {
    pub(crate) fn advance(&mut self,effects:&mut WorldEffects,combat:&mut CombatDirector,cryo:Option<fighting_force_pc_core::pc_cryo_chamber::CryoOpening>)->Result<(),String> {
        // Both callbacks borrow the same context only while invoked. The
        // dispatcher is synchronous and never retains either borrow. ParamSet
        // makes the object-owner and full actor-projectile views exclusive.
        let executable=self.collision.executable_handle();
        let exe=&executable[..];
        let context=std::cell::RefCell::new(self);
        effects.advance_with_cryo_callbacks(combat,exe,cryo,|effects,combat,slot,step| {
            let mut context=context.borrow_mut();
            let BlastContext{run,stage,camera,items,sounds,owners,props,collision,sequence,..}=&mut **context;
            let mut owner_query=owners.p0();
            let mut host=NativeHost{exe,run,stage,camera:camera.current,items,sounds,
                owners:&mut owner_query,props,collision,sequence:sequence.as_deref_mut()};
            pc_owned_blast::scan(step,&mut ContactHost{native:&mut host,effects,combat,slot})?;Ok(())
        },|effects,combat,slot,point|{
            let projectile=effects.jet_projectile(slot)?;
            let mut context=context.borrow_mut();
            let BlastContext{run,camera,items,sounds,owners,art,rules,dev,grapple,grab,target,commands,..}=&mut **context;
            let art=art.as_deref().ok_or("Jet trail contact missing CharacterAssets")?;
            let rules=rules.as_deref().ok_or("Jet trail contact missing DamageRules")?;
            let grapple=grapple.as_deref_mut().ok_or("Jet trail contact missing player grapple owner")?;
            let grab=grab.as_deref_mut().ok_or("Jet trail contact missing enemy grab owner")?;
            let target=target.as_deref_mut().ok_or("Jet trail contact missing HUD target owner")?;
            owners.p1().contact(projectile,point,art,rules,exe,camera,items,effects,combat,sounds,
                grapple,grab,target.get_mut(crate::game::PlayerSlot::FIRST),commands,dev.as_deref().is_some_and(|dev|dev.god_mode),run.ticks+1)
        })?;
        // Source43C0D0 visits the separate sixteen-row action-effect tail
        // after the ordinary pool, including rows allocated this tick.
        let mut context=context.borrow_mut();
        effects.advance_action_effects(exe,&mut context.sounds)
    }
}
struct NativeHost<'a,'ow,'os,'pw,'ps> {
    exe:&'a[u8],run:&'a mut StageRun,stage:&'a StageBlueprint,camera:i16,
    items:&'a mut WorldItems,sounds:&'a mut SoundCueQueue,
    collision:&'a mut WorldCollision,sequence:Option<&'a mut crate::scripted_object_runtime::SequenceObjects>,
    owners:&'a mut Query<'ow,'os,(&'static ActorSlot,&'static Body,Option<&'static PlayerHeading>,Option<&'static EnemyBrain>,&'static mut Fighter,&'static mut crate::actor_contact_history::ActorContactHistory)>,
    props:&'a mut Query<'pw,'ps,&'static mut Prop>,
}
struct ContactHost<'a,'b,'ow,'os,'pw,'ps> {native:&'a mut NativeHost<'b,'ow,'os,'pw,'ps>,effects:&'a mut WorldEffects,combat:&'a mut CombatDirector,slot:usize}
impl pc_owned_blast::Host for ContactHost<'_,'_,'_,'_,'_,'_> {
    fn current_record_owner(&mut self)->Result<i16,String> {self.effects.owned_blast_record_owner(self.slot)}
    fn owner_center(&mut self,owner:i16)->Result<[i32;2],String> {
        let (_,body,_,_,_,_)=self.native.owners.iter().find(|(slot,..)|i16::from(slot.0)==owner)
            .ok_or_else(||format!("BLAST2 owner slot{owner} absent"))?;
        Ok([body.source_position.x,body.source_position.z])
    }
    fn scan_object(&mut self,owner:i16,point:[i32;3])->Result<i32,String> {
        let h=&mut self.native;
        let (_,body,heading,brain,mut fighter,mut history)=h.owners.iter_mut().find(|(slot,..)|i16::from(slot.0)==owner)
            .ok_or_else(||format!("BLAST2 owner slot{owner} absent"))?;
        let heading=heading.map(|heading|heading.index).or_else(||brain.map(|brain|brain.heading_index))
            .ok_or("BLAST2 owner has no authoritative heading")?;
        let rows=h.sequence.as_deref_mut().map(|s|s.ordered_rows_mut()).unwrap_or(&mut[]);
        let hit=canonical_scene_melee::scan(point,&mut history,h.collision,h.run,rows,h.props.iter())?;
        let Some(hit)=hit else{return Ok(0)};
        if let Some(side)=hit.oriented_side {h.run.last_object_contact_side=side;}
        let code=i8::try_from(hit.collision_code).map_err(|_|"BLAST2 callback exceeds source code")?;
        let target=h.collision.callback_target(hit.record_index).ok_or("BLAST2 selected record lost callback owner")?;
        let mut prop=h.props.iter_mut().find(|p|target.matches_prop(p));
        if let Some(prop)=prop.as_deref_mut(){
            let fixture=h.stage.props.iter().find(|p|p.collision_order==prop.collision_order)
                .and_then(|p|p.fixture.as_ref());
            let stage_index=h.stage.stage_id.campaign_index().ok_or("BLAST2 stage has no source index")? as i32;
            let sequence=h.sequence.is_some();
            let special=h.sequence.as_deref().is_some_and(|s|s.is_retained_truck(prop.source_mpd_offset));
            //40A0D0 initializes local_4=0.4391C0 passes the REAL owner actor,
            //unlike43C1C0 null-attacker projectile calls. Preserve both inputs.
            if code==9&&prop.model_id==0x310{
                let following=h.sequence.as_deref_mut().ok_or("BLAST2310 actual scene owner absent")?
                    .model310_following_placement(prop.source_mpd_offset)?;
                return native_map_contact::dispatch_model310_contact(prop,Some(native_map_contact::MapStriker{bonus:&mut fighter.bonus_tokens,heading:heading as i16}),
                    [point[0],point[1],point[2],0],following,native_map_contact::MapContactServices{
                        collision:h.collision,run:h.run,items:h.items,effects:self.effects,combat:self.combat,
                        sounds:h.sounds,exe:h.exe,camera:h.camera,heading,stage_index,sequence:true,special,fixture,scene_rows:None});
            }
            native_map_contact::dispatch_borrowed_with_record(code,native_map_contact::RecordBinding::PhysicalProp,
                prop,&mut fighter,point,native_map_contact::MapContactServices{
                    collision:h.collision,run:h.run,items:h.items,effects:self.effects,combat:self.combat,
                    sounds:h.sounds,exe:h.exe,camera:h.camera,heading,stage_index,sequence,special,fixture,
                    scene_rows:if code==22{h.sequence.as_deref_mut().map(|rows|rows.ordered_rows_mut())}else{None}})
        }else{
            let slot=h.collision.linked_scene_slot(hit.record_index).ok_or("BLAST2 scene contact lacks actual linked slot")?;
            let sequence=h.sequence.as_deref_mut().ok_or("BLAST2 scene contact lacks canonical scene owner")?;
            native_map_contact::dispatch_scene_rows(code,sequence.ordered_rows_mut(),slot,hit.record_index,h.collision,
                [point[0],point[1],point[2],0],u8::try_from(owner).map_err(|_|"BLAST2 owner outside source slots")?,
                body.source_position,heading,breakable_panel_response::Services{exe:h.exe,camera:h.camera,
                    run:h.run,items:h.items,effects:self.effects,combat:self.combat,sounds:h.sounds})
        }
    }
}


