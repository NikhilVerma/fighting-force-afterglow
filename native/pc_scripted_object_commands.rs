//! Script-triggered object activation from PC00409740 and004066e0.
//! Object references are typed indices from ordered initialization.
use crate::pc_scene_static_initializer::SourceSceneObject;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SequenceSound {
    pub id: i32,
    pub volume: i32,
    pub pitch: i32,
}

///00409740 does nothing when no helicopter was registered.
pub fn activate_helicopter(
    objects: &mut [SourceSceneObject],
    helicopter: Option<usize>,
) -> Result<(), String> {
    if let Some(index) = helicopter {
        let object = objects.get_mut(index).ok_or("script helicopter index is outside object collection")?;
        object.initializer.at_1c = 1;
    }
    Ok(())
}

///004066e0 scans all static objects, not just the retained truck reference.
///Each matching truck receives its own ordered sound request.
pub fn activate_army_trucks(objects: &mut [SourceSceneObject]) -> Vec<SequenceSound> {
    let mut sounds = Vec::new();
    for object in objects {
        if object.model_id == 0x30d {
            object.initializer.at_1a = 1;
            sounds.push(SequenceSound { id: 0x6f, volume: 0xff, pitch: 0x1730 });
        }
    }
    sounds
}
