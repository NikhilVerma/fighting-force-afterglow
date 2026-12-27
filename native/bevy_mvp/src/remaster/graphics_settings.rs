//! Keep the world controls in view on a desktop and preserve their focus
//! order in the scroll area at larger UI scales and narrower window sizes.
use super::{Settings, egui};

pub(super) fn draw(ui: &mut egui::Ui, s: &mut Settings) {
    if ui.available_width() >= 670. {
        ui.columns(2, |columns| {
            display(&mut columns[0], s);
            afterglow(&mut columns[1], s);
        });
    } else {
        display(ui, s);
        ui.separator();
        afterglow(ui, s);
    }
}

fn display(ui: &mut egui::Ui, s: &mut Settings) {
    ui.heading("Display");
    ui.checkbox(&mut s.fullscreen, "Borderless fullscreen");
    ui.checkbox(&mut s.vsync, "Vertical sync");
    ui.separator();
    if let Some(style) = super::menu_style::graphics_choice(ui, s.graphics_style()) {
        s.select_graphics(style);
    }
    if !s.modern_raster {
        ui.small("Classic uses the original textures and lighting.");
    }
    ui.add_enabled_ui(s.modern_raster, |ui| {
        ui.checkbox(&mut s.hd_textures, "High-resolution textures")
            .on_hover_text("Switch between the original PC textures and the Afterglow material pack.");
        ui.checkbox(&mut s.lighting, "Per-pixel lighting");
        ui.add_enabled_ui(s.lighting, |ui| {
            ui.add_enabled(
                s.hd_textures,
                egui::Checkbox::new(&mut s.ground_relief, "Ground relief"),
            )
            .on_hover_text("Recess paving joints and worn asphalt in the high-resolution pack. Collision stays flat.");
            ui.checkbox(&mut s.shadows, "Dynamic shadows");
            ui.checkbox(&mut s.ambient_occlusion, "Ambient occlusion");
        });
        ui.add(egui::Slider::new(&mut s.ambient_brightness, 0..=600).text("Ambient brightness"));
        ui.checkbox(&mut s.anisotropic_filtering, "Anisotropic texture filtering (8×)");
    });
}

fn afterglow(ui: &mut egui::Ui, s: &mut Settings) {
    ui.heading("Lighting and motion");
    ui.add_enabled_ui(s.modern_raster && s.lighting, |ui| {
        ui.checkbox(&mut s.afterglow, "Afterglow · cinematic lighting and reflections");
        ui.add_enabled_ui(s.afterglow, |ui| {
            ui.checkbox(&mut s.temporal_aa, "Temporal anti-aliasing")
                .on_hover_text("Stabilize fine detail in motion. Switch off to use SMAA.");
            ui.checkbox(&mut s.motion_blur, "Motion blur")
                .on_hover_text("Short exposure for moving objects and camera pans. Leaves the HUD sharp.");
            ui.add(egui::Slider::new(&mut s.afterglow_ev, -1.0..=1.0)
                .step_by(0.05).fixed_decimals(2).suffix(" EV").text("Exposure"))
                .on_hover_text("0 EV uses the base exposure. The HUD stays at full brightness.");
            ui.separator();
            ui.heading("World and combat");
            ui.checkbox(&mut s.scene.details, "Scenery detail")
                .on_hover_text("Add fitted trim and hardware to cars, architecture and street furniture.");
            ui.checkbox(&mut s.scene.ambience, "Living city")
                .on_hover_text("Animate windblown litter, steam and distant windows.");
            ui.checkbox(&mut s.scene.clear_view, "Fade obstructions")
                .on_hover_text("See through scenery that gets between the camera and either player.");
            ui.checkbox(&mut s.scene.impacts, "Impact effects")
                .on_hover_text("Add directional strikes and flying debris. Adjust hit flashes under Interface.");
            ui.checkbox(&mut s.scene.finisher_slow_motion, "Finisher slow motion")
                .on_hover_text("Briefly slow the last knockout in a fight. Off by default.");
        });
    });
}
