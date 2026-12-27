//! Source GAMEFONT presentation for PC `0044d200` score name entry.

use std::sync::Arc;

use fighting_force_pc_core::{
    pc_asset_repository::AssetRepository,
    pc_frontend_frame_producer::FrontDisplay,
    pc_frontend_mesh_tables::build_frontend_mesh_tables,
    pc_frontend_score_packets::score_packet_frame,
    pc_frontend_selection_frame::FrontSelectionFrame,
    pc_frontend_source_pages::load_frontend_source_pages,
    pc_high_score_view::ScoreDrawCommand,
    pc_hud_font::FontDescriptor,
};

pub struct ScorePresenter {
    pub pages: Arc<Vec<Vec<u16>>>,
    descriptors: Vec<FontDescriptor>,
    depth_bins: Vec<i16>,
    font_base: usize,
}

impl ScorePresenter {
    pub fn load(repository: &AssetRepository) -> Result<Self, String> {
        let tables = build_frontend_mesh_tables(repository)?;
        let font_base = tables.group_bases.iter()
            .find(|(group, _)| *group == 72)
            .ok_or("missing original Stage FE GAMEFONT group")?.1;
        let descriptors = tables.descriptors.iter().zip(&tables.descriptor_sizes)
            .map(|(descriptor, size)| FontDescriptor {
                uv: descriptor.uv_bounds,
                width: size[0] as i16, height: size[1] as i16,
                flags: descriptor.flags as i16, page: descriptor.page,
            }).collect();
        Ok(Self {
            pages: Arc::new(load_frontend_source_pages(repository)?),
            descriptors, depth_bins: tables.depth_bins, font_base,
        })
    }

    pub fn frame(&self, exe: &[u8], commands: &[ScoreDrawCommand])
        -> Result<FrontSelectionFrame, String> {
        let packets = score_packet_frame(exe, commands,
            self.font_base, &self.descriptors)?;
        let display = FrontDisplay::pc_640x480();
        let frame = packets.compose(&self.depth_bins,
            display.background_scale, display.bounds)?;
        if !frame.clear { return Err("PC score frame omitted source clear".into()); }
        Ok(frame.frame)
    }
}
