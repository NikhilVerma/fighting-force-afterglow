//! CCT resource boundary shared by camera004045a0 and object00404610.
//! Source rows are sampled directly; optional visual interpolation is separate.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct TrackRow { pub values:[i16;6] }
#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) struct CinematicTrack { rows:Vec<TrackRow> }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct CameraSample {pub position:[i32;3],pub yaw:i16,pub pitch:i16}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct ObjectSample {pub position:[i32;3],pub yaw:i16,pub pitch:i16,pub roll:i16}
impl CinematicTrack {
    pub(crate) fn parse(bytes:&[u8])->Result<Self,String>{
        if bytes.len()<2{return Err("CCT missing signed row count".into())}
        let count=i16::from_le_bytes(bytes[..2].try_into().unwrap());
        if count<=0{return Err("CCT row count must be positive".into())}
        if bytes.len()!=2+count as usize*12{return Err("CCT declared row count differs from resource length".into())}
        let rows=bytes[2..].chunks_exact(12).map(|row|TrackRow{values:std::array::from_fn(|i|
            i16::from_le_bytes(row[i*2..i*2+2].try_into().unwrap()))}).collect();
        Ok(Self{rows})
    }
    pub(crate) fn len(&self)->usize{self.rows.len()}
    fn row(&self,index:usize)->Result<TrackRow,String>{self.rows.get(index).copied().ok_or_else(||format!("CCT row{index} outside {} rows",self.len()))}
    ///Source camera global limit is not necessarily this resource's row count.
    ///C11 phase300 must choose C12 before sampling; never mask that with a clamp.
    pub(crate) fn camera(&self,tick:usize,limit:usize)->Result<CameraSample,String>{
        let last=limit.checked_sub(1).ok_or("CCT camera limit is zero")?;
        let v=self.row(tick.min(last))?.values;
        Ok(CameraSample{position:position(v),yaw:v[3],pitch:v[4].wrapping_neg()})
    }
    pub(crate) fn object(&self,tick:usize)->Result<ObjectSample,String>{
        let v=self.row(tick)?.values;
        Ok(ObjectSample{position:position(v),yaw:v[3],pitch:v[4],roll:v[5]})
    }
}
fn position(v:[i16;6])->[i32;3]{[i32::from(v[0]).wrapping_shl(16),
    i32::from(v[1]).wrapping_neg().wrapping_shl(16),i32::from(v[2]).wrapping_neg().wrapping_shl(16)]}

