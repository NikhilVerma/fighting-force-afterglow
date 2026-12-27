//! Draw callbacks for the opening and the five stage transitions. PC 00443990
//! calls through 00c72780. Only models those scenes load are admitted.
use fighting_force_pc_core::pc_cinematic_model_draw::CampaignCallback;



#[cfg(feature = "owner-data")]
fn address(model: i32) -> Result<Option<u32>, String> {
    use crate::{interstage_descriptors::INTERSTAGE, intro_c1_descriptor};
    let handlers = fighting_force_pc_core::pc_local_catalog::scene_draw_handlers()?;
    // The PC table also covers hundreds of models these scenes never load.
    // The scene loaders decide which ones belong here.
    let loaded = intro_c1_descriptor::models()?.iter().any(|row| row.id == model)
        || INTERSTAGE.iter().any(|scene| {
            scene.models.iter().any(|row| row.0 == model)
                || scene.aliases.iter().any(|row| row.0 == model)
        });
    let index = usize::try_from(model).ok().filter(|_| loaded);
    Ok(index.and_then(|index| handlers.get(index).copied()))
}



pub(crate) fn binding(model: i32) -> Result<CampaignCallback, String> {
    let address = address(model)?
        .ok_or_else(|| format!("campaign model{model:x} lacks recovered source draw callback"))?;
    CampaignCallback::from_address(address)
        .ok_or_else(|| format!("source callback{address:x} is not implemented"))
}


