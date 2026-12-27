//!Canonical ending scene rows; no item/effect pools, clock or GPU state.
use crate::{
    cinematic_assets::{Cinematic, NativeCinematicAssets},
    cinematic_frame_composition::SceneObject,
    cinematic_island_world::{CanonicalIslandWorld, CinematicShake},
    cinematic_track::{CameraSample, ObjectSample},
    enemy_combat::CombatDirector,
    game::{world_effects::WorldEffects, world_items::WorldItems},
    game_audio::SoundCueQueue,
    prison_timeline::{self, CinematicObject},
};
use fighting_force_pc_core::{
    pc_item_update_registry, pc_ordered_map_assets::initialize_bound_map_for_stage,
    pc_scene_static_initializer::SourceSceneObject,
};
#[derive(Clone)]
pub(crate) struct CinematicSceneState {
    pub kind: Cinematic,
    pub rows: Vec<SourceSceneObject>,
    pub count: usize,
    pub shake: CinematicShake,
    ///43B770 decrements sourceC5DE58;432680 does not reset it.
    pub event_cooldown: i32,
    prison: Option<SourceSceneObject>,
}
pub(crate) struct PreparedSceneState {
    pub state: CinematicSceneState,
    pub post_load_rng: u32,
}
fn object(row: &SourceSceneObject) -> CinematicObject {
    CinematicObject {
        model: row.model_id,
        pose: ObjectSample {
            position: [row.position.x, row.position.y, row.position.z],
            yaw: row.orientation.yaw as i16,
            pitch: row.orientation.pitch as i16,
            roll: row.orientation.roll as i16,
        },
    }
}
impl CinematicSceneState {
    ///CPU preflight only. Returned post-load RNG MUST become the shared stream
    ///at commit, not discarded or independently reseeded from wall time.
    pub(crate) fn prepare(
        exe: &[u8],
        assets: &NativeCinematicAssets,
        incoming_rng: u32,
        incoming_heading: i16,
        event_cooldown: i32,
        incoming_shake: CinematicShake,
    ) -> Result<PreparedSceneState, String> {
        let initialized = initialize_bound_map_for_stage(
            exe,
            &assets.map,
            incoming_rng,
            incoming_heading,
            Some(assets.cinematic.index() as usize),
        )?;
        if !initialized.items.is_empty() {
            return Err("ending map has dynamic placements requiring a canonical item initializer transaction".into());
        }
        let mut rows = initialized.objects;
        let expected = match assets.cinematic {
            Cinematic::Island => &[0x1bc, 0x1bf][..],
            Cinematic::Prison => &[0x1c3][..],
        };
        if rows.iter().map(|r| r.model_id).collect::<Vec<_>>() != expected {
            return Err(
                "actual ending map static row identities/order differ from source init".into(),
            );
        }
        let count = rows.len();
        let prison = (assets.cinematic == Cinematic::Prison).then(|| rows[0]);
        rows.resize(
            match assets.cinematic {
                Cinematic::Island => 6,
                Cinematic::Prison => 7,
            },
            SourceSceneObject::default(),
        );
        Ok(PreparedSceneState {
            state: Self {
                kind: assets.cinematic,
                rows,
                count,
                shake: incoming_shake,
                event_cooldown,
                prison,
            },
            post_load_rng: initialized.post_load_rng_state,
        })
    }
    ///Caller sampled camera before timeline; Prison returns the actual C12
    ///override so world/render use the same final source sample.
    pub(crate) fn advance_timeline(
        &mut self,
        exe: &[u8],
        assets: &NativeCinematicAssets,
        tick: usize,
        items: &mut WorldItems,
        effects: &mut WorldEffects,
        combat: &mut CombatDirector,
        sounds: &mut SoundCueQueue,
    ) -> Result<CameraSample, String> {
        if assets.cinematic != self.kind {
            return Err("ending scene/assets mismatch".into());
        }
        match self.kind {
            Cinematic::Island => {
                let camera = assets
                    .tracks
                    .get("C9_01.CCT")
                    .ok_or("C9 camera missing")?
                    .camera(tick, 600)?;
                let mut adapter = CanonicalIslandWorld {
                    exe,
                    assets,
                    rows: &mut self.rows,
                    scene_count: &mut self.count,
                    items,
                    effects,
                    combat,
                    sounds,
                    shake: &mut self.shake,
                    camera_yaw: camera.yaw,
                };
                adapter.preflight()?;
                crate::island_timeline::advance(exe, tick, &mut adapter)?;
                Ok(camera)
            }
            Cinematic::Prison => {
                let snapshot = prison_timeline::frame(
                    assets,
                    tick,
                    object(&self.prison.ok_or("original prison row missing")?),
                )?;
                self.count = snapshot.objects.len();
                for (row, sample) in self.rows.iter_mut().zip(snapshot.objects) {
                    row.model_id = sample.model;
                    row.position.x = sample.pose.position[0];
                    row.position.y = sample.pose.position[1];
                    row.position.z = sample.pose.position[2];
                    row.orientation.yaw = sample.pose.yaw as u16;
                    row.orientation.pitch = sample.pose.pitch as u16;
                    row.orientation.roll = sample.pose.roll as u16;
                }
                Ok(snapshot.camera)
            }
        }
    }
    ///Ending33/34 take no43B770 stage-specific branch.43B000 still walks
    ///static callbacks; fail any non-null unsupported callback before writes.
    ///Caller must establish source441720 actor-model reset before this pass.
    pub(crate) fn advance_world(&mut self, actors_disabled: bool) -> Result<(), String> {
        if !actors_disabled {
            return Err("ending world pass requires source-disabled actor pool".into());
        }
        for row in &self.rows[..self.count] {
            if let Some(callback) = pc_item_update_registry::callback_address(row.model_id)? {
                return Err(format!(
                    "ending static callback{callback:08x} needs concrete world service"
                ));
            }
        }
        if self.event_cooldown > 0 {
            self.event_cooldown -= 1;
        }
        self.shake.advance_world();
        Ok(())
    }
    pub(crate) fn model_snapshot(&self) -> Vec<SceneObject> {
        self.rows[..self.count]
            .iter()
            .map(|r| {
                let o = object(r);
                SceneObject {
                    model: o.model,
                    pose: o.pose,
                }
            })
            .collect()
    }
    ///For the existing assembler's Prison input; this is original initialized
    ///MPD placement, not the current CELL/ZENG replacement after tick300.
    pub(crate) fn original_prison(&self) -> Result<CinematicObject, String> {
        self.prison
            .as_ref()
            .map(object)
            .ok_or("scene is not initialized Prison".into())
    }
}



impl CinematicSceneState {
    pub(crate) fn original_prison_row(&self)->Option<SourceSceneObject>{self.prison}
    ///Only typed validated snapshot parts; no model/MPD reload or RNG calls.
    pub(crate) fn restore_semantic(kind:Cinematic,rows:Vec<SourceSceneObject>,count:usize,
        shake:CinematicShake,event_cooldown:i32,prison:Option<SourceSceneObject>)->Result<Self,String>{
        let capacity=match kind{Cinematic::Island=>6,Cinematic::Prison=>7};
        if rows.len()!=capacity||count>capacity||rows.iter().any(|r|!(0..0x399).contains(&r.model_id)){return Err("invalid restored cinematic row bounds".into());}
        match(kind,prison){(Cinematic::Island,None)=>{},(Cinematic::Prison,Some(p))if p.model_id==0x1c3=>{},_=>return Err("invalid original prison checkpoint".into())}
        Ok(Self{kind,rows,count,shake,event_cooldown,prison})
    }
}

impl CinematicSceneState {
    ///Exhaustive semantic boundary, including the private original Prison row.
    pub(crate) fn checkpoint_fields(&self)->(Cinematic,&[SourceSceneObject],usize,[i32;2],i32,Option<&SourceSceneObject>){
        let Self{kind,rows,count,shake,event_cooldown,prison}=self;
        let CinematicShake{horizontal,secondary}=shake;
        (*kind,rows,*count,[*horizontal,*secondary],*event_cooldown,prison.as_ref())
    }
}
