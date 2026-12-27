//! GAMEFONT packets for the original PC score and name-entry screens.
//!
//! Source text/layout comes from `pc_high_score_view`; this boundary uses
//! the same Stage FE atlas and glyph emitters as the menu and HUD.

use crate::pc_frontend_draw_queue::{
    flush_ordered_front_queue, FrontQueueDraw, FrontQueueInput, FrontSpriteSource,
};
use crate::pc_frontend_font_draw::gradient_text_packets;
use crate::pc_frontend_selection_frame::{FrontSelectionDraw, FrontSelectionFrame};
use crate::pc_frontend_selection_render_requests::selection_queue_requests;
use crate::pc_high_score_view::ScoreDrawCommand;
use crate::pc_hud_font::{text_packets, FontDescriptor, GlyphPacket};
use crate::pc_hud_font_widths::original_font_widths;
use crate::pc_level_data::pe_offset;

pub struct ScorePacketFrame {
    /// `00446eb0` clear before glyph submission; the nonqualifying hold has
    /// this command with an empty packet list.
    pub clear: bool,
    pub submitted: Vec<(GlyphPacket, FrontSpriteSource)>,
}

pub struct ScoreComposedFrame {
    pub clear: bool,
    pub frame: FrontSelectionFrame,
}

pub fn score_packet_frame(
    exe: &[u8], commands: &[ScoreDrawCommand], font_base: usize,
    descriptors: &[FontDescriptor],
) -> Result<ScorePacketFrame, String> {
    let widths = original_font_widths(exe)?;
    let mut clear = false;
    let mut submitted = Vec::new();
    for command in commands {
        match command {
            ScoreDrawCommand::Clear => {
                if clear || !submitted.is_empty() {
                    return Err("PC score clear follows glyph submission".into());
                }
                clear = true;
            }
            ScoreDrawCommand::Font { text, x, y } => {
                submitted.extend(text_packets(text, *x, *y, font_base, false,
                    descriptors, &widths).map_err(str::to_string)?
                    .into_iter().map(|packet| (packet, FrontSpriteSource::OrdinaryType6)));
            }
            ScoreDrawCommand::Gradient { text, x, y, palette_va } => {
                let at = pe_offset(exe, *palette_va)?;
                let palette: [u8; 12] = exe.get(at..at + 12)
                    .ok_or("short PC score gradient palette")?.try_into().unwrap();
                submitted.extend(gradient_text_packets(exe, text, *x, *y,
                    palette, font_base, false, descriptors)?
                    .into_iter().map(|packet| (packet, FrontSpriteSource::GradientType8)));
            }
        }
    }
    Ok(ScorePacketFrame { clear, submitted })
}

impl ScorePacketFrame {
    /// The same `00424aa0` depth-bin queue used by Stage FE menu glyphs.
    pub fn queued_draws(
        &self, depth_bins: &[i16], scale: [f32; 2], bounds: [f32; 2],
    ) -> Result<Vec<FrontQueueDraw>, &'static str> {
        let inputs = self.submitted.iter()
            .map(|(packet, source)| FrontQueueInput::Glyph(packet, *source))
            .collect::<Vec<_>>();
        flush_ordered_front_queue(&inputs, depth_bins, scale, bounds)
    }


    /// Compose a score-only Stage FE frame over the PC's clear. Both normal
    /// font and gradient name packets use the shared front-end draw queue.
    pub fn compose(
        &self, depth_bins: &[i16], scale: [f32; 2], bounds: [f32; 2],
    ) -> Result<ScoreComposedFrame, String> {
        let queue = self.queued_draws(depth_bins, scale, bounds)
            .map_err(str::to_string)?;
        let requests = selection_queue_requests(&queue).map_err(str::to_string)?;
        let mut draws = Vec::with_capacity(self.submitted.len());
        for item in queue {
            match item {
                FrontQueueDraw::Indexed { draw, .. } => draws.push(FrontSelectionDraw::Indexed {
                    page: draw.page, flags: draw.flags,
                    vertices: draw.vertices, indices: draw.indices,
                }),
                FrontQueueDraw::Primitive(batch) if batch.vertices.is_empty() => {}
                _ => return Err("PC score queue contains a nonfont draw".into()),
            }
        }
        Ok(ScoreComposedFrame { clear: self.clear,
            frame: FrontSelectionFrame { draws, requests } })
    }
}
