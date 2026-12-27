//! Actor pose-cache angles, including latent entries left by a larger model.
//!43FE90 clears the stage slab;42CAB0 does not clear it when a slot is reused.
pub const SOURCE_ANGLE_CAPACITY:usize=(0x238-0x118)/6;
#[derive(Clone,Debug,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
#[serde(try_from="RetainedSkeletonSnapshot",into="RetainedSkeletonSnapshot")]
pub struct RetainedSkeletonCache {
    entries:[[i16;3];SOURCE_ANGLE_CAPACITY],
    joint_count:usize,
}
impl RetainedSkeletonCache {
    pub fn try_new(joint_count:usize)->Result<Self,String>{
        if joint_count==0||joint_count>SOURCE_ANGLE_CAPACITY{return Err("actor skeleton exceeds original per-slot angle capacity".into())}
        Ok(Self{entries:[[0;3];SOURCE_ANGLE_CAPACITY],joint_count})
    }
    pub fn new(joint_count:usize)->Self{Self::try_new(joint_count).expect("source skeleton dimensions")}
    pub fn angles(&self)->&[[i16;3]]{&self.entries[..self.joint_count]}
    pub fn latent_angles(&self)->&[[i16;3];SOURCE_ANGLE_CAPACITY]{&self.entries}
    pub fn publish_decoded(&mut self,rotations:&[[i16;3]])->Result<(),String>{
        if rotations.len()!=self.joint_count{return Err(format!("decoded skeleton has {} joints, actor skeleton has {}",rotations.len(),self.joint_count))}
        self.entries[..self.joint_count].copy_from_slice(rotations);Ok(())
    }
    ///Allocation changes model dimensions, not the slot's retained angle slab.
    ///Primary decode0 overwrites its active prefix; arrivals/bikes do not.
    pub fn inherit_slot(&mut self,previous:&Self,already_decoded:bool){
        let decoded=self.entries;
        self.entries=previous.entries;
        if already_decoded{self.entries[..self.joint_count].copy_from_slice(&decoded[..self.joint_count]);}
    }
    pub fn reset_to_bind_pose(&mut self){self.entries.fill([0;3]);}
}


///Owned disk value. The entire retained slab survives a smaller active model.
///The wire length is validated rather than depending on usize or a large-array codec.
#[derive(Clone,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct RetainedSkeletonSnapshot {
    joint_count:u8,
    entries:Vec<[i16;3]>,
}
impl From<RetainedSkeletonCache> for RetainedSkeletonSnapshot {
    fn from(cache:RetainedSkeletonCache)->Self {
        Self {joint_count:cache.joint_count as u8,entries:cache.entries.to_vec()}
    }
}
impl TryFrom<RetainedSkeletonSnapshot> for RetainedSkeletonCache {
    type Error=String;
    fn try_from(snapshot:RetainedSkeletonSnapshot)->Result<Self,String> {
        let mut cache=Self::try_new(usize::from(snapshot.joint_count))?;
        cache.entries=snapshot.entries.try_into().map_err(|entries:Vec<[i16;3]>|
            format!("saved retained skeleton has {} angle entries, expected {SOURCE_ANGLE_CAPACITY}",entries.len()))?;
        Ok(cache)
    }
}

