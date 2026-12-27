//! Camera eligibility uses actual allocated actor owners, not combat roles.
use super::*;
pub(super) type Rows<'w,'s> = Query<'w,'s,(
    &'static ActorSlot, &'static Body, Option<&'static Fighter>,
    Option<&'static bike_integrity::BikeIntegrity>, Option<&'static EnemyBrain>,
    Option<&'static ScriptedActorPlayback>, Has<BikeActor>, Has<VehicleBrain>,
),Without<Player>>;

pub(super) fn collect(rows:&Rows<'_,'_>)->Result<Vec<CameraSubject>,String>{
    let mut subjects=[None;6];
    for(slot,body,fighter,integrity,brain,playback,bike,vehicle) in rows.iter(){
        let kind=actor_presence::kind_from_owners(false,None,brain,playback,vehicle,bike)?;
        if actor_presence::project(*slot,false,kind,None)?.is_none(){continue}
        let health=match(fighter,integrity){
            (None,Some(integrity)) if kind==51=>i32::from(integrity.current_integrity()),
            (Some(fighter),None) if kind!=51=>fighter.health,
            _=>return Err(format!("camera actor slot{} kind{kind} has no unique source vitality owner",slot.0)),
        };
        let index=usize::from(slot.0-2);
        if subjects[index].is_some(){return Err(format!("camera actor slot{} has duplicate active owners",slot.0))}
        subjects[index]=Some(CameraSubject{slot:slot.0,kind,health,position:body.source_position});
    }
    Ok(subjects.into_iter().flatten().collect())
}
