//!The island's inlined111-pool operations reuse the car fragment initializer.
use fighting_force_pc_core::{
    pc_car_final_effects::{self, EffectPool},
    pc_rng_stream::{DrawSource, RandomWordSource},
};
pub(crate) fn blast(pool: &mut EffectPool, model: i32, position: [i32; 3]) -> Option<usize> {
    pc_car_final_effects::spawn_scene_model(pool, model, position)
}
///Caller already drew model at418A2E. Full pool consumes no five field draws.
///The shared initializer performs actual40D960 twice, resetting age after each.
pub(crate) fn wreck(
    exe: &[u8],
    pool: &mut EffectPool,
    model: i32,
    position: [i32; 3],
    rng: &mut dyn RandomWordSource,
) -> Result<Option<usize>, String> {
    if !(0x382..=0x385).contains(&model) {
        return Err("island wreck model outside actual four loaded meshes".into());
    }
    pc_car_final_effects::spawn_fragment_with_draw_sources(
        exe,
        pool,
        model,
        position,
        rng,
        [0x418a70, 0x418a97, 0x418aa2, 0x418aad, 0x418abc].map(DrawSource::IslandRandom),
    )
}
