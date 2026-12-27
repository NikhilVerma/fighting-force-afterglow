//! Group movement and combat side by side at desktop widths. Narrow windows
//! retain the same controls and focus order in one scrolling column.
use super::{Settings, egui};
use crate::user_settings::{MAX_ACTION_BUFFER_MS, MAX_HIT_GRACE_MS};

pub(super) fn draw(ui: &mut egui::Ui, s: &mut Settings) {
    use crate::damage::Difficulty;
    ui.horizontal_wrapped(|ui| {
        ui.heading("Difficulty");
        for (difficulty, name) in [
            (Difficulty::Easy, "Easy"),
            (Difficulty::Normal, "Normal"),
            (Difficulty::Hard, "Hard"),
        ] {
            ui.selectable_value(&mut s.difficulty, difficulty, name);
        }
        ui.small("Loading a save restores its difficulty.");
    });
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut s.responsive_controls, "Modern controls");
        ui.small("Turn off for the original movement and attack rules.");
    });
    ui.add_space(8.);
    if ui.available_width() >= 670. {
        ui.columns(2, |columns| {
            movement(&mut columns[0], s);
            combat(&mut columns[1], s);
        });
    } else {
        movement(ui, s);
        ui.separator();
        combat(ui, s);
    }
}

fn movement(ui: &mut egui::Ui, s: &mut Settings) {
    ui.heading("Movement");
    ui.add_enabled_ui(s.responsive_controls, |ui| {
        ui.add(
            egui::Slider::new(&mut s.walk_scale, 0.5..=2.0)
                .text("Walking speed")
                .suffix("×"),
        );
        ui.add(
            egui::Slider::new(&mut s.run_scale, 0.5..=2.0)
                .text("Running speed")
                .suffix("×"),
        );
        ui.checkbox(&mut s.toggle_run, "Tap Run to toggle sprint");
        ui.checkbox(&mut s.newest_direction, "Prefer the last direction pressed");
        ui.checkbox(
            &mut s.precision_stick,
            "Precision walking with the left stick",
        );
    });
    ui.add_space(6.);
    ui.add(
        egui::Slider::new(&mut s.animation_blend_ms, 0..=150)
            .text("Animation blend time")
            .suffix(" ms"),
    );
    ui.small("Blending smooths the pose without delaying your input.");
}

fn combat(ui: &mut egui::Ui, s: &mut Settings) {
    ui.heading("Combat & pickups");
    ui.add_enabled_ui(s.responsive_controls, |ui| {
        ui.add(
            egui::Slider::new(&mut s.action_buffer_ms, 0..=MAX_ACTION_BUFFER_MS)
                .text("Action input buffer")
                .suffix(" ms"),
        );
        ui.small("Tap early to queue a move. Set to 0 ms for no queue.");
        ui.checkbox(&mut s.animation_cancels, "Cancel light attacks early");
        ui.small("Turn during a hit to move as soon as it lands.");
        ui.checkbox(&mut s.hold_to_chain, "Hold punch to chain strikes");
        ui.checkbox(
            &mut s.separate_interact,
            "Only use Interact for pickups and rails",
        );
        ui.checkbox(
            &mut s.action_hints,
            "Show hints for missed grabs and interactions",
        );
        ui.add_space(6.);
        ui.add(
            egui::Slider::new(&mut s.hit_grace_ms, 0..=MAX_HIT_GRACE_MS)
                .text("Protection after a hit")
                .suffix(" ms"),
        );
        ui.small("The blue line below health shows the time left. Set to 0 to disable.");
    });
}
