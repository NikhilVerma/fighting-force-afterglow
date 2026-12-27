//!Stable digest of the already decoded immutable source resources. No IO/RNG.
use crate::campaign_scene_assets::CampaignSceneResources;
use fighting_force_pc_core::pc_level_data::CollisionGeometry;
pub(crate) fn digest(a: &CampaignSceneResources) -> Result<[u8; 32], String> {
    let mut h = blake3::Hasher::new();
    h.update(b"campaign-scene-assets-v1");
    macro_rules! n {
        ($v:expr) => {
            h.update(&($v).to_le_bytes());
        };
    }
    macro_rules! len {
        ($v:expr) => {
            n!(($v as u64));
        };
    }
    n!(a.source_stage_index);
    len!(a.duration);
    len!(a.camera_limit);
    n!(a.music);
    for k in a.players.slots() {
        n!(k);
    }
    let r = &a.resources;
    len!(r.group_bases.len());
    for (g, b) in &r.group_bases {
        n!(*g);
        n!(*b);
    }
    len!(r.textures.descriptors.len());
    for d in &r.textures.descriptors {
        for v in d.bounds {
            n!(v.to_bits());
        }
        for v in d.size {
            n!(v);
        }
        n!(d.flags);
        n!(d.page);
    }
    for p in 0..14 {
        for &v in r
            .textures
            .source_page(p)
            .ok_or("immutable campaign source page missing")?
        {
            n!(v);
        }
    }
    let mut models = r.models.iter().collect::<Vec<_>>();
    models.sort_by_key(|(id, _)| *id);
    len!(models.len());
    for (id, m) in models {
        n!(id);
        len!(m.vertices.len());
        for v in &m.vertices {
            for &x in v {
                n!(x);
            }
        }
        len!(m.faces.len());
        for f in &m.faces {
            for v in f.indices {
                n!(v);
            }
            n!(f.flags);
            n!(f.descriptor_index);
            n!(u8::from(f.line));
        }
    }
    len!(r.tracks.len());
    for (name, t) in &r.tracks {
        len!(name.len());
        h.update(name.as_bytes());
        len!(t.len());
        for i in 0..t.len() {
            let p = t.object(i)?;
            for v in p.position {
                n!(v);
            }
            n!(p.yaw);
            n!(p.pitch);
            n!(p.roll);
        }
    }
    for &v in &r.terrain_tiles {
        n!(v);
    }
    len!(r.terrain.len());
    for &v in &r.terrain {
        n!(v);
    }
    len!(r.sky.len());
    for &v in &r.sky {
        n!(v);
    }
    len!(r.map.objects.len());
    for o in &r.map.objects {
        len!(o.mpd_offset);
        n!(o.code);
        n!(o.model_id);
        n!(o.x_fixed_16_16);
        n!(o.z_fixed_16_16);
    }
    len!(r.map.collision_records.len());
    for c in &r.map.collision_records {
        len!(c.mpd_offset);
        n!(c.type_code);
        n!(c.runtime_type);
        n!(c.initial_collision_gate);
        for v in c.bounds {
            n!(v);
        }
        match c.geometry {
            CollisionGeometry::Rectangle {
                min_x,
                max_x,
                min_z,
                max_z,
            } => {
                n!(0u8);
                for v in [min_x, max_x, min_z, max_z] {
                    n!(v);
                }
            }
            CollisionGeometry::Circle {
                center_x,
                center_z,
                radius,
            } => {
                n!(1u8);
                for v in [center_x, center_z, radius] {
                    n!(v);
                }
            }
        }
    }
    Ok(*h.finalize().as_bytes())
}
