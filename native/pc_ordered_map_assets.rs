//! Executable-data boundary for the pure ordered placement initializer.
use crate::{
    pc_level_data::{pe_offset, StageMap},
    pc_model_initial_height::PC_INITIAL_HEIGHTS,
    pc_ordered_stage_heights::apply_model_heights,
    pc_ordered_stage_map::{initialize_ordered_placements, BoundPlacement, OrderedMapInit},
    pc_rng::PcRng,
    pc_scene_static_initializer::InitializerTables,
    pc_stage_initial_state::item_default_use_count,
};

fn image_i16(exe: &[u8], va: u32) -> Result<i16, String> {
    let offset = pe_offset(exe, va)?;
    let bytes: [u8; 2] = exe
        .get(offset..offset + 2)
        .ok_or_else(|| format!("short PC initializer table at {va:#x}"))?
        .try_into()
        .map_err(|_| format!("short PC initializer table at {va:#x}"))?;
    Ok(i16::from_le_bytes(bytes))
}

/// Source-ordered `00431ba0` object and item initialization from an already
/// bound PC stage map. The caller supplies the campaign RNG state and current
/// `00c7888c` heading; neither is inferred from the stage or a new process.
/// This factory reads the original angle tables, applies the verified common
/// item-use table, and performs the final static model-height pass. It does
/// not load scene assets, map collisions, or later stage callbacks.
pub fn initialize_bound_map(
    exe: &[u8],
    map: &StageMap,
    incoming_rng: u32,
    current_heading: i16,
) -> Result<OrderedMapInit, String> {
    initialize_bound_map_for_stage(exe,map,incoming_rng,current_heading,None)
}

///Explicit source C5A6B8 boundary. A placement-only caller cannot infer the
///stage-tail branch from the model names or count of MPD placements.
pub fn initialize_bound_map_for_stage(
    exe:&[u8],map:&StageMap,incoming_rng:u32,current_heading:i16,
    campaign_index:Option<usize>,
) -> Result<OrderedMapInit,String> {
    let mut angle_x = [0i16; 2048];
    let mut angle_z = [0i16; 2048];
    for (index, word) in angle_x.iter_mut().enumerate() {
        *word = image_i16(exe, 0x0046_7f50 + index as u32 * 2)?;
    }
    for (index, word) in angle_z.iter_mut().enumerate() {
        *word = image_i16(exe, 0x0046_8350 + index as u32 * 2)?;
    }
    let tables = InitializerTables {
        barrier_yaws: [
            image_i16(exe, 0x004605b0)? as u16,
            image_i16(exe, 0x004605b2)? as u16,
            image_i16(exe, 0x004605b4)? as u16,
            image_i16(exe, 0x004605b6)? as u16,
        ],
        angle_x: &angle_x,
        angle_z: &angle_z,
        model_2e3_x_basis: image_i16(exe, 0x0046_8220)?,
        model_2e3_z_basis: image_i16(exe, 0x0046_8e20)?,
    };
    let placements = map
        .objects
        .iter()
        .map(|object| BoundPlacement {
            mpd_offset: object.mpd_offset,
            model_id: object.model_id,
            x_fixed: object.x_fixed_16_16,
            z_fixed: object.z_fixed_16_16,
        })
        .collect::<Vec<_>>();
    let mut random = PcRng::new(incoming_rng);
    let mut initialized = initialize_ordered_placements(
        &placements,
        &mut random,
        current_heading,
        &tables,
        &|model| Ok(i16::from(item_default_use_count(model))),
    )?;
    //431DD8..431DFA runs after the placement walk and before model heights.
    //The source slab is zeroed; only model123 and Z=0x180000 are written.
    //This is not an MPD placement and consumes no RNG or initializer call.
    if campaign_index==Some(1) {
        if initialized.objects.len()>=128{return Err("Stage12 tail exceeds source scene pool".into())}
        initialized.objects.push(crate::pc_scene_static_initializer::SourceSceneObject::placement(0x7b,0,0x180000));
        initialized.origins.push(crate::pc_ordered_stage_map::ObjectOrigin{
            mpd_offset:usize::MAX,
            generated_by:crate::pc_ordered_stage_map::GeneratedBy::StageTail00431dd8,
            parent_slot:None,
        });
    }
    apply_model_heights(&mut initialized.objects, &PC_INITIAL_HEIGHTS)?;
    Ok(initialized)
}

/// Initial image words at 00460098. These are cold-process inputs, not
/// stage-reset defaults; callers retain live values across stage changes.
pub fn subway_initial_acceleration(exe: &[u8]) -> Result<[i16; 2], String> {
    Ok([image_i16(exe,0x0046_0098)?,image_i16(exe,0x0046_009a)?])
}
