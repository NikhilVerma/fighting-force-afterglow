//!Owned CPU asset relocation for a disposable cinematic view. No file/device IO.
//!Only the four asset types made by native cinematic publishers are admitted.
use crate::cinematic_projection::CinematicMaterial;
use bevy::{asset::{AssetId,VisitAssetDependencies}, prelude::*};
use std::collections::HashMap;

pub(crate) struct CachedCinematicAssets {
    images: Vec<(AssetId<Image>, Image)>,
    meshes: Vec<(AssetId<Mesh>, Mesh)>,
    materials: Vec<(AssetId<CinematicMaterial>, CinematicMaterial)>,
    colors: Vec<(AssetId<ColorMaterial>, ColorMaterial)>,
}
pub(crate) struct CinematicEntityMap(pub(crate) HashMap<Entity, Entity>);
impl CinematicEntityMap {
    pub(crate) fn entity(&self, old: Entity) -> Entity {
        self.0[&old]
    }
}
pub(crate) struct CinematicAssetMap {
    images: HashMap<AssetId<Image>, Handle<Image>>,
    meshes: HashMap<AssetId<Mesh>, Handle<Mesh>>,
    materials: HashMap<AssetId<CinematicMaterial>, Handle<CinematicMaterial>>,
    colors: HashMap<AssetId<ColorMaterial>, Handle<ColorMaterial>>,
}
///The parent keeps this token inside one composed admitted view transaction.
///Old view release must not remove the destination asset STORE resources.
pub(crate) struct AdmittedCinematicAssets {
    cache: CachedCinematicAssets,
    world: bevy::ecs::world::WorldId,
}
impl CachedCinematicAssets {
    ///Scratch must contain ONLY new cinematic-owned render assets. It has its
    ///own asset allocators; their handles must NEVER be copied into live views.
    pub(crate) fn capture(scratch: &World) -> Result<Self, String> {
        fn owner<T: Asset>(w: &World) -> Result<&Assets<T>, String> {
            w.get_resource::<Assets<T>>().ok_or_else(|| {
                format!(
                    "cinematic scratch asset store missing: {}",
                    std::any::type_name::<T>()
                )
            })
        }
        let cache = Self {
            images: owner::<Image>(scratch)?
                .iter()
                .map(|(id, a)| (id, a.clone()))
                .collect(),
            meshes: owner::<Mesh>(scratch)?
                .iter()
                .map(|(id, a)| (id, a.clone()))
                .collect(),
            materials: owner::<CinematicMaterial>(scratch)?
                .iter()
                .map(|(id, a)| (id, a.clone()))
                .collect(),
            colors: owner::<ColorMaterial>(scratch)?
                .iter()
                .map(|(id, a)| (id, a.clone()))
                .collect(),
        };
        //Native model/environment/newspaper material factories own only their
        //base-color texture. Validate those links now, before live publication.
        for (_, m) in &cache.materials {
            let mut supported=HashMap::new();
            for image in [&m.base.base_color_texture,&m.base.emissive_texture,&m.base.metallic_roughness_texture,&m.base.normal_map_texture,&m.base.occlusion_texture,&m.base.depth_map].into_iter().flatten(){cache.require_image(image)?;*supported.entry(image.id().untyped()).or_insert(0usize)+=1;}
            let mut actual=HashMap::new();m.base.visit_dependencies(&mut |id|{*actual.entry(id).or_insert(0usize)+=1;});
            if actual!=supported{return Err("cinematic material has an unsupported extra texture dependency; cannot relocate it without a named owner mapping".into());}
        }
        for (_, m) in &cache.colors {
            if let Some(image) = &m.texture {
                cache.require_image(image)?;
            }
        }
        Ok(cache)
    }
    pub(crate) fn require_image(&self, h: &Handle<Image>) -> Result<(), String> {
        if self.images.iter().any(|(id, _)| *id == h.id()) {
            Ok(())
        } else {
            Err("cinematic scratch image link escapes its owned cache".into())
        }
    }
    pub(crate) fn require_mesh(&self, h: &Handle<Mesh>) -> Result<(), String> {
        if self.meshes.iter().any(|(id, _)| *id == h.id()) {
            Ok(())
        } else {
            Err("cinematic scratch mesh link escapes its owned cache".into())
        }
    }
    pub(crate) fn require_mesh_id(&self, id: AssetId<Mesh>) -> Result<(), String> {
        if self.meshes.iter().any(|(owned, _)| *owned == id) {
            Ok(())
        } else {
            Err("cinematic scratch mesh template identity escapes its owned cache".into())
        }
    }
    pub(crate) fn require_material(&self, h: &Handle<CinematicMaterial>) -> Result<(), String> {
        if self.materials.iter().any(|(id, _)| *id == h.id()) {
            Ok(())
        } else {
            Err("cinematic scratch 3D material link escapes its owned cache".into())
        }
    }
    pub(crate) fn require_color(&self, h: &Handle<ColorMaterial>) -> Result<(), String> {
        if self.colors.iter().any(|(id, _)| *id == h.id()) {
            Ok(())
        } else {
            Err("cinematic scratch 2D material link escapes its owned cache".into())
        }
    }
    pub(crate) fn admit(self, world: &World) -> Result<AdmittedCinematicAssets, String> {
        if !world.contains_resource::<Assets<Image>>()
            || !world.contains_resource::<Assets<Mesh>>()
            || !world.contains_resource::<Assets<CinematicMaterial>>()
            || !world.contains_resource::<Assets<ColorMaterial>>()
        {
            return Err("cinematic destination lost an admitted render asset store".into());
        }
        Ok(AdmittedCinematicAssets {
            cache: self,
            world: world.id(),
        })
    }
}
impl AdmittedCinematicAssets {
    ///Use only inside the composed exclusive view commit. Registers cached CPU
    ///objects and patches owned texture handles; does not decode any source.
    pub(crate) fn publish(self, world: &mut World) -> CinematicAssetMap {
        debug_assert_eq!(self.world, world.id());
        let CachedCinematicAssets {
            images,
            meshes,
            materials,
            colors,
        } = self.cache;
        let images = images
            .into_iter()
            .map(|(old, image)| (old, world.resource_mut::<Assets<Image>>().add(image)))
            .collect::<HashMap<_, _>>();
        let meshes = meshes
            .into_iter()
            .map(|(old, mesh)| (old, world.resource_mut::<Assets<Mesh>>().add(mesh)))
            .collect();
        let materials = materials
            .into_iter()
            .map(|(old, mut material)| {
                for image in [&mut material.base.base_color_texture,&mut material.base.emissive_texture,&mut material.base.metallic_roughness_texture,&mut material.base.normal_map_texture,&mut material.base.occlusion_texture,&mut material.base.depth_map].into_iter().flatten(){*image=images[&image.id()].clone();}
                (
                    old,
                    world
                        .resource_mut::<Assets<CinematicMaterial>>()
                        .add(material),
                )
            })
            .collect();
        let colors = colors
            .into_iter()
            .map(|(old, mut material)| {
                if let Some(image) = &mut material.texture {
                    *image = images[&image.id()].clone();
                }
                (
                    old,
                    world.resource_mut::<Assets<ColorMaterial>>().add(material),
                )
            })
            .collect();
        CinematicAssetMap {
            images,
            meshes,
            materials,
            colors,
        }
    }
}
impl CinematicAssetMap {
    //Only validated owners may call these during infallible publication.
    pub(crate) fn image(&self, h: &Handle<Image>) -> Handle<Image> {
        self.images[&h.id()].clone()
    }
    pub(crate) fn mesh(&self, h: &Handle<Mesh>) -> Handle<Mesh> {
        self.meshes[&h.id()].clone()
    }
    pub(crate) fn mesh_id(&self, id: AssetId<Mesh>) -> AssetId<Mesh> {
        self.meshes[&id].id()
    }
    pub(crate) fn material(&self, h: &Handle<CinematicMaterial>) -> Handle<CinematicMaterial> {
        self.materials[&h.id()].clone()
    }
    pub(crate) fn color(&self, h: &Handle<ColorMaterial>) -> Handle<ColorMaterial> {
        self.colors[&h.id()].clone()
    }
}

