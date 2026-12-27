//!44BD80/44BD30: draw-only lift bands, reading the one Stage72 motion offset.
//!Model registrations are supplied by416540; no scene rows or clocks are copied.
pub const DRAW_BAND_COUNT: usize = 15;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawPart {
    pub model: i32,
    pub translation_y: i32,
}
///The primary row's own model is submitted first at its existing object matrix.
///Returned entries are the additional44BD80 model submissions in source order.
pub fn additional_parts(environment_offset: i32) -> Vec<DrawPart> {
    let relative = environment_offset.wrapping_neg();
    let bands = [
        (0, 0x1b8),
        (0x5c0, 0x1b8),
        (0xb80, 0x1b8),
        (0x1140, 0x1b8),
        (0x1700, 0x1b7),
        (0x2480, 0x1b5),
        (0x3200, 0x1b6),
        (0x3f80, 0x1b5),
        (0x4d00, 0x1b6),
        (0x5a80, 0x1b5),
        (0x6800, 0x1b6),
        (0x7580, 0x1b5),
        (0x8300, 0x1b6),
        (0x9080, 0x1b9),
        (0x9e00, 0x1ba),
    ];
    bands
        .into_iter()
        .filter_map(|(distance, model)| {
            let y = relative.wrapping_add(distance);
            (y > -0x1000 && y < 0x800 && (distance != 0 || environment_offset != 0x1000)).then_some(
                DrawPart {
                    model,
                    translation_y: y.wrapping_shl(16),
                },
            )
        })
        .collect()
}
