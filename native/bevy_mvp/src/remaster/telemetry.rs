//! Fixed-tick input and state trace for reproducing player reports.
use crate::game::{PlayerIntents, PlayerSlot};
use super::{
    camera_heading::CameraHeading,
    content::PropKind,
    enemy_life::EnemyDeath,
    enemy_reaction::EnemyReaction,
    enemy_combat::CombatDirector,
    game::world_items::{EnemyEquipment, ItemLocation, PlayerEquipment, WorldItems},
    game::enemy_targeting::EnemyTarget,
    game::{
        ActorSlot, Body, Enemy, EnemyBrain, Fighter, GamePhase, Player, PlayerStride, Prop, StageRun,
        VehicleBrain,
    },
    player_heading::PlayerHeading,
    player_life::PlayerLives,
};
use bevy::prelude::*;
use std::{
    fs::{self, File, OpenOptions},
    io::{BufWriter, Write},
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
    time::{Instant, SystemTime, UNIX_EPOCH},
};
static NEXT_SESSION_LOG: AtomicU64 = AtomicU64::new(1);



#[derive(Resource)]
pub struct Telemetry {
    /// None in a minimal session: callers keep one path and nothing is stored.
    writer: Option<BufWriter<File>>,
    events: Option<BufWriter<File>>,
    path: PathBuf,
    started: Instant,
    last_pickup_admission: Option<(u64, String)>,
    ordinary_recent: std::collections::VecDeque<serde_json::Value>,
    ordinary_last: std::collections::BTreeMap<(u8, String), (u64, String)>,
    ordinary_sequence: u64,
    ordinary_epoch: u64,
    ordinary_evicted: u64,
    ordinary_bytes: usize,
    ordinary_capped: bool,
    ordinary_cap_omitted: u64,
    ordinary_last_streamed_sequence: Option<u64>,
    last_event_write_error: Option<String>,
}

impl Telemetry {
    pub fn new(path: Option<PathBuf>) -> Result<Self, String> {
        let automatic = path.is_none();
        let path = if let Some(path) = path {
            path
        } else {
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            crate::user_storage::log_directory()?
                .join(format!("session-{stamp}-{}-{}.tsv", std::process::id(), NEXT_SESSION_LOG.fetch_add(1, Ordering::Relaxed)))
        };
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
        }
        //Default sessions must never truncate another session's diagnostics.
        //An explicit caller path retains its existing overwrite semantics.
        let file = if automatic { OpenOptions::new().write(true).create_new(true).open(&path) } else { File::create(&path) }
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let events_path = path.with_extension("events.tsv");
        let events_file = if automatic { OpenOptions::new().write(true).create_new(true).open(&events_path) } else { File::create(&events_path) }
            .map_err(|error| format!("{}: {error}", events_path.display()))?;
        let mut events = BufWriter::new(events_file);
        writeln!(events, "tick\telapsed_ms\tkind\tdetail").map_err(|error| error.to_string())?;
        events.flush().map_err(|error| error.to_string())?;
        let mut writer = BufWriter::new(file);
        writeln!(
            writer,
            "tick\telapsed_ms\tphase\twave\tplayer_x\tplayer_z\thealth\tlives\tenemies\tprops\tgate_health\tmove_x\tmove_z\tsprint\tattack\tactive_action\taction_frame\tenemy_state\tplayer_heading\tcamera_heading\tpickup_clip\tpickup_frame\tright_item\tground_items\theld_action\theld_frame\theld_uses\tdropped_items\trng_state\tattack_enabled\tattack_prediction\tstage_section\tstage_progress\tkills\tcamera_x_fixed\tcamera_y_fixed\tcamera_z_fixed\tcamera_pitch\tscore\tbonus_tokens\tenemy_claims\tclaim_capacity\tenemy_item_state\tleft_item\tleft_uses\tprimary_held\tprimary_buffer_until\tright_model\tleft_model\tenemy_source_state\tmaximum_health\tcampaign_route\tobject_state\tobject_motion\tprop_effect_frames\tprop_shake\tloose_parts\tsource_action_state\tstage_id\tordinary_source_state"
        )
        .map_err(|error| error.to_string())?;
        writer.flush().map_err(|error| error.to_string())?;
        Ok(Self::with_files(path, Some(writer), Some(events)))
    }

    /// No trace, event or decision history. `path` still locates the session
    /// folder, created only if the player requests a report.
    pub(crate) fn silent(path: PathBuf) -> Self { Self::with_files(path, None, None) }
    pub(crate) fn records(&self) -> bool { self.writer.is_some() }

    fn with_files(path: PathBuf, writer: Option<BufWriter<File>>, events: Option<BufWriter<File>>) -> Self {
        Self {
            writer,
            events,
            path,
            started: Instant::now(),
            last_pickup_admission: None,
            ordinary_recent: Default::default(),
            ordinary_last: Default::default(),
            ordinary_sequence: 0,
            ordinary_epoch: 0,
            ordinary_evicted: 0,
            ordinary_bytes: 0,
            ordinary_capped: false,
            ordinary_cap_omitted: 0,
            ordinary_last_streamed_sequence: None,
            last_event_write_error: None,
        }
    }

    ///A held primary may retry every tick. Record only changed admission
    ///inputs/outcome; ordinary snapshots still retain the full input timeline.
    pub(crate) fn record_pickup_admission(&mut self,tick:u64,detail:&str){
        if !self.records() { return; }
        if let Some((previous_tick, previous_detail)) = &mut self.last_pickup_admission
            && previous_detail == detail
            && (*previous_tick == tick || previous_tick.checked_add(1) == Some(tick))
        {
            *previous_tick = tick;
            return;
        }
        self.last_pickup_admission=Some((tick,detail.to_string()));
        self.record_event(tick,"pickup_admission",detail);
    }
    pub(crate) fn ordinary_decision_epoch(&self)->u64{self.ordinary_epoch}
    /// Diagnostic identity only; never serialized into gameplay snapshots.
    pub(crate) fn begin_ordinary_decision_epoch(&mut self, tick: u64, reason: &str) {
        self.ordinary_epoch = self.ordinary_epoch.saturating_add(1);
        self.ordinary_recent.clear();
        self.ordinary_last.clear();
        self.record_event(tick,"ordinary_decision_epoch",reason);
    }
    /// Session diagnostics only: a bounded full recent history plus a capped
    /// transition stream. Neither deduplication nor limits affect simulation.
    pub(crate) fn record_ordinary_decision(&mut self, tick: u64, slot: u8, phase: &str, reason: &str, detail: serde_json::Value) {
        if !self.records() || !(2..8).contains(&slot) || !matches!(phase, "plan" | "close" | "defense_admission" | "defense_evaluation" | "defense_result") { return; }
        self.ordinary_sequence = self.ordinary_sequence.saturating_add(1);
        let event = serde_json::json!({"epoch":self.ordinary_epoch,"sequence":self.ordinary_sequence,"tick":tick,"slot":slot,"phase":phase,"reason":reason,"detail":detail});
        if self.ordinary_recent.len() == 512 {
            self.ordinary_recent.pop_front();
            self.ordinary_evicted = self.ordinary_evicted.saturating_add(1);
        }
        self.ordinary_recent.push_back(event.clone());
        // Tick/RNG/cursor time do not belong in this transition signature.
        let signature = format!("{reason}:{}:{}:{}:{}", detail.get("session_entity").unwrap_or(&serde_json::Value::Null), detail.get("action_after").unwrap_or(&serde_json::Value::Null),
            detail.get("target").unwrap_or(&serde_json::Value::Null), detail.get("accepted_slot").unwrap_or(&serde_json::Value::Null));
        let key = (slot, phase.to_owned());
        let emit = self.ordinary_last.get(&key).is_none_or(|(last_tick,last)| *last != signature || tick.saturating_sub(*last_tick) >= 30);
        if !emit { return; }
        self.ordinary_last.insert(key, (tick,signature));
        let text = event.to_string();
        const LIMIT: usize = 4 * 1024 * 1024;
        if self.ordinary_capped || self.ordinary_bytes.saturating_add(text.len()+128) > LIMIT {
            self.ordinary_cap_omitted = self.ordinary_cap_omitted.saturating_add(1);
            if !self.ordinary_capped {
                self.ordinary_capped = true;
                self.record_event(tick,"ordinary_decision_stream_capped","decision byte limit reached; recent history remains in issue context; input/state journals continue");
            }
            return;
        }
        self.ordinary_bytes += text.len()+128;
        if self.write_event(tick,"ordinary_decision",&text).is_ok() {
            self.ordinary_last_streamed_sequence = Some(self.ordinary_sequence);
        }
    }
    pub(crate) fn recent_ordinary_decisions(&self) -> serde_json::Value {
        serde_json::json!({"schema_version":1,"epoch":self.ordinary_epoch,"capacity":512,"sequence":self.ordinary_sequence,
            "evicted":self.ordinary_evicted,"stream_bytes":self.ordinary_bytes,"stream_capped":self.ordinary_capped,
            "cap_omitted":self.ordinary_cap_omitted,"last_streamed_sequence":self.ordinary_last_streamed_sequence,
            "event_write_error":self.last_event_write_error,
            "events":self.ordinary_recent})
    }

    pub fn flush(&mut self) -> Result<(), String> {
        for file in [&mut self.writer, &mut self.events].into_iter().flatten() {
            file.flush().map_err(|e|e.to_string())?;
        }
        Ok(())
    }

    pub fn path(&self) -> &PathBuf {
        &self.path
    }

    fn write_event(&mut self, tick: u64, kind: &str, detail: &str) -> std::io::Result<()> {
        let Some(events) = self.events.as_mut() else { return Ok(()) };
        let detail = detail.replace(['\t', '\n', '\r'], " ");
        let result = writeln!(events, "{tick}\t{}\t{kind}\t{detail}", self.started.elapsed().as_millis())
            .and_then(|_| events.flush());
        if let Err(error) = &result {
            self.last_event_write_error = Some(format!("tick {tick}: {error}"));
        }
        result
    }

    pub fn record_event(&mut self, tick: u64, kind: &str, detail: &str) {
        let _ = self.write_event(tick, kind, detail);
    }
}

pub fn record_tick(
    stage: Option<Res<crate::content::StageBlueprint>>,
    mut telemetry: ResMut<Telemetry>,
    phase: Res<State<GamePhase>>,
    run: Res<StageRun>,
    camera: Res<CameraHeading>,
    intents: Res<PlayerIntents>,
    items: Res<WorldItems>,
    lives: Res<PlayerLives>,
    combat: Res<CombatDirector>,
    route: Res<crate::campaign_route::CampaignRoute>,
    player: Query<(&ActorSlot, &Body, &Fighter, &PlayerHeading, &PlayerEquipment, &PlayerStride), With<Player>>,
    enemies: Query<
        (
            Entity,
            &Body,
            &Fighter,
            &EnemyBrain,
            &ActorSlot,
            &EnemyEquipment,
            Option<&EnemyReaction>,
            Option<&EnemyDeath>,
            Option<&VehicleBrain>,
        ),
        With<Enemy>,
    >,
    props: Query<&Prop>,
    source_actions: Query<(&ActorSlot, &crate::source_action_playback::SourceActionPlayback)>,
    ordinary_actions: Query<(
        &ActorSlot,
        &crate::game::scripted_movement_owner::ScriptedActorPlayback,
        Option<&crate::enemy_combat::ComboState>,
        Option<&EnemyBrain>,
    ), With<Enemy>>,
) {
    if !telemetry.records() { return; }
    //Observing all actual player rows does not admit or join a game session.
    //Keep the original Solo TSV schema while retaining both fixed-tick inputs
    //and outcomes in the event journal when a paired World is being inspected.
    if player.iter().count()>1 {
        let mut rows=player.iter().collect::<Vec<_>>();rows.sort_by_key(|row|row.0.0);
        for (slot,body,fighter,heading,equipment,stride) in rows {
            let Ok(owner)=PlayerSlot::new(slot.0)else{continue};
            let intent=intents.get(owner);
            let detail=serde_json::json!({"player":slot.0,"phase":format!("{:?}",phase.get()),
                "stage":stage.as_ref().map(|s|s.stage_id.as_str()),
                "position_fixed":[body.source_position.x,body.source_position.z],
                "health":fighter.health,"maximum_health":fighter.maximum_health,
                "lives":lives.get(owner).remaining,"score":lives.get(owner).score,"heading":heading.index,
                "right_item":equipment.right,"left_item":equipment.left,"moving":stride.moving,
                "attack":fighter.attack.map(|a|format!("{:?}:{}",a.kind,a.frame)),
                "input":{"movement":intent.movement.to_array(),"sprint":intent.sprint,
                    "primary_held":intent.primary_held,"camera_distance_held":intent.camera_distance_held,
                    "queued_attack":intent.queued_attack.map(|a|format!("{a:?}")),
                    "attack_expires":intent.queued_attack_expires_at,"queued_jump":intent.queued_jump,
                    "jump_expires":intent.queued_jump_expires_at,
                    "applied_attack":intent.applied_attack.map(|a|format!("{a:?}"))}});
            telemetry.record_event(run.ticks,"player_tick",&detail.to_string());
        }
    }
    let intent = intents.get(PlayerSlot::FIRST);
    let Some((_,body,fighter,heading,equipment,stride))=player.iter().find(|row|row.0.0==0)else{return};
    let attack = intent
        .applied_attack
        .map(|kind| format!("{kind:?}"))
        .unwrap_or_default();
    let elapsed_ms = telemetry.started.elapsed().as_millis();
    let Some(writer) = telemetry.writer.as_mut() else { return };
    let enemy_rows = enemies
        .iter()
        .map(|(entity, body, fighter, brain, slot, _, reaction, death, vehicle)| {
            let action = if let Some(vehicle) = vehicle {
                format!("vehicle:{:?}:{}", vehicle.motion.phase, vehicle.age_ticks)
            } else if let Some(death) = death {
                format!("corpse:{}", death.counter)
            } else if let Some(reaction) = reaction {
                format!("reaction:{}:{:?}", reaction.clip.name(), reaction.progress)
            } else if let Some(frame) = brain.birth_frame {
                format!("birth:{frame}")
            } else if let Some(phase) = brain.weapon_phase {
                let (clip, frame) = phase.clip_and_frame();
                format!("{clip}:{frame}")
            } else if let Some(pickup) = brain.pickup {
                format!("pickup:{:#x}:{}", pickup.source_slot(), pickup.frame)
            } else if let Some(attack) = fighter.attack {
                format!("{:?}:{}", attack.kind, attack.frame)
            } else {
                format!("{:?}:{}", brain.motion, brain.motion_frame)
            };
            (entity.index(), slot.0, format!(
                "{:.9},{:.9},hp={},heading={},{}",
                body.position.x, body.position.y, fighter.health,
                brain.heading_index, action
            ))
        })
        .collect::<Vec<_>>();
    let enemy_state = enemy_rows.iter().map(|(entity, _, state)| format!("{entity}:{state}"))
        .collect::<Vec<_>>().join(";");
    let mut source_rows = enemy_rows.iter().collect::<Vec<_>>();
    source_rows.sort_by_key(|(_, slot, _)| *slot);
    let enemy_source_state = source_rows.into_iter().map(|(_, slot, state)| format!("{slot}:{state}"))
        .collect::<Vec<_>>().join(";");
    let _ = write!(
        writer,
        "{}\t{}\t{:?}\t{}\t{:.9}\t{:.9}\t{}\t{}\t{}\t{}\t{}\t{:.3}\t{:.3}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        run.ticks,
        elapsed_ms,
        phase.get(),
        run.wave,
        body.position.x,
        body.position.y,
        fighter.health,
        lives.get(crate::game::PlayerSlot::FIRST).remaining,
        enemies.iter().count(),
        props.iter().count(),
        props
            .iter()
            .find(|prop| prop.kind == PropKind::Gate)
            .map(|prop| prop.health)
            .unwrap_or(0),
        intent.movement.x,
        intent.movement.y,
        u8::from(intent.sprint),
        attack,
        fighter.attack.map(|action| format!("{:?}", action.kind))
            .or_else(|| stride.jump.map(|_| "JUMP1".to_string()))
            .unwrap_or_default(),
        fighter.attack.map(|action| action.frame.to_string())
            .or_else(|| stride.jump.map(|jump| jump.frame.to_string()))
            .unwrap_or_default(),
        enemy_state,
        heading.index,
        camera.current,
        equipment.animation.map_or("", |action| action.clip),
        equipment
            .animation
            .map_or(String::new(), |action| action.frame.to_string()),
        equipment
            .right
            .map_or(String::new(), |slot| slot.to_string()),
        items
            .slots
            .iter()
            .filter(|item| item.location == ItemLocation::Ground)
            .count(),
        equipment.held_action.map_or("", |action| action.clip),
        equipment
            .held_action
            .map_or(String::new(), |action| action.frame.to_string()),
        equipment
            .right.or(equipment.left)
            .and_then(|slot| items.slots.get(slot))
            .map_or(String::new(), |item| item.use_count.to_string()),
        items.slots.iter().enumerate()
            .filter(|(_, item)| item.location == ItemLocation::Dropped)
            .map(|(slot, item)| format!(
                "{slot}:{},{},{},uses={},speed={},model={}",
                item.position.x, item.y_fixed, item.position.z, item.use_count,
                item.free_motion.as_ref().map_or(0, |motion| motion.speed()), item.model_id
            ))
            .collect::<Vec<_>>().join(";"),
        combat.rng_state(),
        u8::from(stride.attack_history.enabled),
        stride.attack_history.predicted_category,
    );
    let pose = camera.pose();
    let _ = write!(
        writer,
        "\t{:?}\t{:?}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        run.section, run.progress, run.kills,
        pose.offset[0], pose.offset[1], pose.offset[2], pose.pitch, lives.get(crate::game::PlayerSlot::FIRST).score,
        fighter.bonus_tokens,
        enemies.iter().map(|(entity, _, _, brain, _, _, _, _, _)| format!(
            "{}:{:?}:{:?}", entity.index(), brain.claim, brain.target
        )).collect::<Vec<_>>().join(";"),
        combat.claim_capacity(),
        enemies.iter().map(|(_, _, _, brain, slot, equipment, _, _, _)| format!(
            "{}:mode={},index={},action={},right={},left={}",
            slot.0,
            if matches!(brain.target, Some(EnemyTarget::Item(_))) { 4 } else { match brain.claim {
                super::enemy_claims::ClaimMode::Unassigned => 0,
                super::enemy_claims::ClaimMode::Primary => 1,
                super::enemy_claims::ClaimMode::Secondary => 2,
            } },
            match brain.target {
                Some(EnemyTarget::Player(index)) => i32::from(index),
                Some(EnemyTarget::Item(index)) => index as i32,
                None => -1,
            },
            brain.pickup.map_or(-1, |action| i32::from(action.source_slot())),
            equipment.right.map_or(-1, |index| index as i32),
            equipment.left.map_or(-1, |index| index as i32),
        )).collect::<Vec<_>>().join(";"),
        equipment.left.map_or(String::new(), |slot| slot.to_string()),
        equipment.left.and_then(|slot| items.slots.get(slot))
            .map_or(String::new(), |item| item.use_count.to_string()),
        u8::from(intent.primary_held), intent.primary_buffer_expires_at,
        equipment.right.and_then(|slot| items.slots.get(slot))
            .map_or(String::new(), |item| item.model_id.to_string()),
        equipment.left.and_then(|slot| items.slots.get(slot))
            .map_or(String::new(), |item| item.model_id.to_string()),
        enemy_source_state,
    );
    let mut object_rows = props.iter().map(|prop| (
        prop.collision_order, format!("{:x}:{}:{}:{}", prop.source_mpd_offset,
            prop.model_id, prop.collision_code, prop.health),
    )).collect::<Vec<_>>();
    object_rows.sort_by_key(|row| row.0);
    let object_state = object_rows.into_iter().map(|row|row.1).collect::<Vec<_>>().join(";");
    let mut motion_rows = props.iter().map(|prop| (prop.collision_order,
        format!("{:x}:{}:{}:{}:{}:{}", prop.source_mpd_offset,prop.bounce_y_fixed,
            prop.tilt_angle,prop.roll_angle,prop.impact_ticks,prop.smoke_ticks),
    )).collect::<Vec<_>>();
    motion_rows.sort_by_key(|row|row.0);
    let object_motion = motion_rows.into_iter().map(|row|row.1).collect::<Vec<_>>().join(";");
    let loose_parts = items.slots.iter().enumerate().filter(|(_,item)|item.location == ItemLocation::LoosePart)
        .map(|(slot,item)| format!("{slot}:{}:{},{},{}:angle={}:spin={}",item.model_id,
            item.position.x,item.y_fixed,item.position.z,
            item.source_spawn.and_then(|s|s.field_12).unwrap_or(0),item.use_count))
        .collect::<Vec<_>>().join(";");
    // Keep raw playback beside the generic motion summary. Dedicated actors
    // own their action state independently from EnemyBrain.motion.
    let mut action_rows=source_actions.iter().map(|(slot,playback)| {
        let pose=playback.pose();
        (slot.0,format!("{}:action={}:events={:x}:finished={}:clip={}:frame={}",
            slot.0,playback.action(),playback.events(),u8::from(playback.finished()),
            pose.map_or("",|p|p.clip.as_str()),pose.map_or(-1,|p|p.frame as i32)))
    }).collect::<Vec<_>>();
    action_rows.sort_by_key(|row|row.0);
    let source_action_state=action_rows.into_iter().map(|row|row.1).collect::<Vec<_>>().join(";");
    //Ordinary actors wrap their ONE clock; the standalone-component query
    //above cannot see it. Keep existing columns unchanged and append this
    //authoritative post-tick owner view, not EnemyBrain.motion's old summary.
    let mut ordinary_rows = ordinary_actions.iter().map(|(slot, owner, combo, brain)| {
        let playback = owner.source_playback();
        let (kind, source_stage) = owner.source_identity();
        let pose = playback.pose();
        let optional = |value: Option<u64>| value.map_or_else(|| "missing".to_string(), |v| v.to_string());
        let row = format!(
            "{}:kind={}:source_stage={}:action={}:next_frame={}:events={:x}:finished={}:event_count={}:clip={}:pose_frame={}:b0={}:mvs_word_cursor={}:ec={}:grace={}:selector={}",
            slot.0, kind, source_stage, playback.action(), playback.next_frame(),
            playback.events(), u8::from(playback.finished()), playback.action_event_count(),
            pose.map_or("", |p| p.clip.as_str()), pose.map_or(-1, |p| p.frame as i32),
            optional(combo.map(|c| c.ready_at)),
            combo.and_then(|c| c.cursor.checked_mul(3)).map_or_else(|| "missing".to_string(), |v| v.to_string()),
            optional(brain.map(|b| b.attack_retry_at)),
            brain.map_or_else(|| "missing".to_string(), |b| b.spawn_grace_remaining.to_string()),
            brain.map_or_else(|| "missing".to_string(), |b| b.melee_selector.to_string()),
        );
        (slot.0, row)
    }).collect::<Vec<_>>();
    ordinary_rows.sort_by_key(|row| row.0);
    let ordinary_source_state = ordinary_rows.into_iter().map(|row| row.1).collect::<Vec<_>>().join(";");
    let _ = writeln!(writer, "\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}", fighter.maximum_health,
        route.source_byte(), object_state,object_motion,run.prop_effect_frames,run.prop_shake,loose_parts,source_action_state,stage.as_ref().map_or("",|stage|stage.stage_id.as_str()),ordinary_source_state);
    // A short input/state tail survives a crash without spending much per tick.
    let _ = writer.flush();
}
