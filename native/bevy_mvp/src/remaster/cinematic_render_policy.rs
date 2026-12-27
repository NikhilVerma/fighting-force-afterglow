//! Source44DD00 ending policy in PC depth units; no GPU capability guesses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Scene { Island, Prison }
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Shade { pub start: f32, pub shift: u32 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FogColor { Source808090, Black }
///421970(0x80)'s actual result, not the host renderer's inferred support.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Inputs { pub enabled: bool, pub capability: bool }
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Policy {
    pub far: f32,
    ///44DD00 does not initialize68/6C on all branches; preserve prior state.
    pub shade: Shade,
    pub hardware_fog: bool,
    pub software_depth_shading: bool,
    ///Source60D54C write happens before the capability test even on failure.
    pub requested_color: Option<FogColor>,
}
///The resolver models state writes; the caller applies device fog only when
///hardware_fog is true. Source initial device fog disable always happens.
pub(crate) fn resolve(scene: Scene, input: Inputs, prior_shade: Shade) -> Policy {
    let index=match scene {Scene::Island=>33,Scene::Prison=>34};
    for_campaign_index(index,input,prior_shade).expect("known cinematic policy index")
}

///Source44DD00 policy for engine cinematics27..34. This chooses render
///behavior; it neither invents a Windows device nor changes gameplay state.
pub(crate) fn for_campaign_index(index: i32, input: Inputs, prior_shade: Shade) -> Result<Policy,String> {
    if !(27..=34).contains(&index) {return Err("unsupported campaign cinematic render policy".into())}
    let mut p = Policy { far: 65535.0, shade: prior_shade,
        hardware_fog: false, software_depth_shading: false, requested_color: None };
    if !input.enabled { return Ok(p); }
    if index==27 {
        //City introduction sets depth parameters BEFORE the capability test;
        //its software fallback differs from the other cinematic branches.
        p.shade=Shade{start:4100.0,shift:4};p.far=8400.0;
        p.requested_color=Some(FogColor::Black);
        p.hardware_fog=input.capability;p.software_depth_shading=!input.capability;
        return Ok(p);
    }
    p.requested_color=Some(if index==34{FogColor::Black}else{FogColor::Source808090});
    if !input.capability { return Ok(p); }
    p.hardware_fog=true;
    if matches!(index,32|33) {
        p.shade=Shade{start:3000.0,shift:3};p.far=7000.0;
    } else {
        p.shade=Shade{start:3200.0,shift:4};p.far=9400.0;
    }
    Ok(p)
}

