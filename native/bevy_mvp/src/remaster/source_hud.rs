//! The PC gameplay HUD rendered into a small transparent Bevy image.
//! Layout, glyph advances, cell texture and health fill come from the PC
//! packet path (00449ad0, 00444830 and 004463c0). Bevy owns the image.

use crate::stage_catalog::StageId;
use bevy::prelude::Resource;
use fighting_force_pc_core::{
    pc_asset_repository::AssetRepository,
    pc_assets::pc_rgb555_rgba,
    pc_character_texture_pages::TexturePages,
    pc_hud_font::{FontDescriptor, GlyphPacket, glyph_index, text_packets},
    pc_hud_font_widths::original_font_widths,
    pc_hud_health::{HealthInput, health_draws,health_draws_right},
    pc_hud_score::{format_score, numeric_advances, numeric_packets},
    pc_player_character::{PcPlayerCharacter, solo_score_x},
};
use std::path::Path;

pub const WIDTH: usize = 320;
// The selected target is drawn at y=36 with its health strip below y=46.
pub const HEIGHT: usize = 64;
pub const GAME_OVER_HEIGHT: usize = 64;
pub const AMMO_HEIGHT: usize = 32;
pub const AMMO_Y: f32 = 200.0;
/// Original Stage 11 Hawk actor +0x48 is 384; starting/current health is 380.
pub const HAWK_MAX_HEALTH: i16 = 384;

/// An alternate typeface may take over a glyph at its PC packet origin.
/// The PC still lays out each line, including the paired score advances.
#[derive(Clone, Copy, Debug)]
pub(crate) struct HudLetter {
    pub ascii: u8,
    pub x: i32,
    pub y: i32,
    pub advance: i32,
}

pub(crate) type Lettering<'a> = Option<&'a mut Vec<HudLetter>>;

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum HudSide{Primary,Secondary}

impl HudSide {
    /// Packed positions passed to the two health callbacks in PC 00449ad0.
    pub(crate) fn player_bar(self) -> (i16, i16) {
        match self {
            Self::Primary => (16, 25),
            Self::Secondary => (290, 26),
        }
    }
}

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(crate) struct HudTitleAnchors{pub name_x:i32,pub score_x:i32}

pub struct TargetHud<'a> {
    pub name: &'a str,
    pub kind: i16,
    pub health: i16,
    pub displayed_health: i16,
    pub maximum_health: i16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeldItemHud {
    pub model_id: i32,
    pub uses: i16,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HeldAmmoHud {
    pub right: Option<HeldItemHud>,
    pub left: Option<HeldItemHud>,
}

#[derive(Resource)]
pub struct SourceHudArt {
    pages: TexturePages,
    descriptors: Vec<FontDescriptor>,
    widths: [i8; 64],
    right_widths:[i8;64],
    score_x: [i32; 5],
    score_advances: [i8; 100],
}

impl SourceHudArt {
    pub fn from_stage(
        repository: &AssetRepository,
        root: &Path,
        stage: &StageId,
    ) -> Result<Self, String> {
        let record = repository.read_record(&stage.stage_wad(), "GAMEFONT.PDT")?;
        let mut pages = TexturePages::default();
        pages.append_normal_group(&record.region[..record.declared_len], true)?;
        let descriptors = pages
            .descriptors
            .iter()
            .map(|source| FontDescriptor {
                uv: source.bounds,
                width: source.size[0] as i16,
                height: source.size[1] as i16,
                flags: source.flags as i16,
                page: source.page as i16,
            })
            .collect();
        let exe = fighting_force_pc_core::pc_assets::installed_image(root)?;
        let mut score_x = [0; 5];
        for character in PcPlayerCharacter::ALL {
            score_x[character.index()] = solo_score_x(&exe, character)?;
        }
        let right_at=fighting_force_pc_core::pc_level_data::pe_offset(&exe,0x46ea68)?;
        let right=exe.get(right_at..right_at+64).ok_or("short449AD0 right-anchor width table")?;
        Ok(Self {
            right_widths:std::array::from_fn(|index|right[index]as i8),
            pages,
            descriptors,
            widths: original_font_widths(&exe)?,
            score_x,
            score_advances: numeric_advances(&exe)?,
        })
    }

    fn text(&self, pixels: &mut [u8], text: &str, x: i32, y: i32) -> Result<(), String> {
        self.text_bytes(pixels, text.as_bytes(), x, y)
    }

    fn text_bytes(&self, pixels: &mut [u8], text: &[u8], x: i32, y: i32) -> Result<(), String> {
        self.print_text(pixels, text, x, y, None)
    }

    fn print_text(&self, pixels: &mut [u8], text: &[u8], x: i32, y: i32, letters: Lettering<'_>) -> Result<(), String> {
        let packets = text_packets(text, x, y, 0, false, &self.descriptors, &self.widths)?;
        self.print_packets(pixels, text, &packets, letters);
        Ok(())
    }

    fn print_packets(&self, pixels: &mut [u8], text: &[u8], packets: &[GlyphPacket], mut letters: Lettering<'_>) {
        let visible = text.iter().copied().filter(|&ch| ch != b' ');
        for (i, (ascii, packet)) in visible.zip(packets).enumerate() {
            let origin = packet.vertices[0];
            if let Some(ref mut cells) = letters
                && ascii.is_ascii_alphanumeric()
            {
                let nominal = i32::from(self.widths[glyph_index(ascii)]) + 1;
                let advance = packets.get(i+1).map_or(nominal, |next| {
                    (next.vertices[0].x as i32 - origin.x as i32).clamp(1, nominal.max(1))
                });
                cells.push(HudLetter { ascii, x: origin.x as i32, y: origin.y as i32, advance });
            } else {
                self.glyph(pixels, packet);
            }
        }
    }

    ///440BC0 submits this literal through449A70 at source screen Y120.
    ///449A70 measures46EA68; glyph submission444830 advances46E950.
    pub(crate) fn game_over_anchor_x(&self)->Result<i32,String>{
        Ok(160-(self.right_text_width(b"GAME OVER")?>>1))
    }
    pub fn game_over_strip(&self) -> Result<Vec<u8>, String> {
        self.caption_with_letters(None)
    }

    pub(crate) fn caption_with_letters(&self, letters: Lettering<'_>) -> Result<Vec<u8>, String> {
        let mut pixels=vec![0;WIDTH*GAME_OVER_HEIGHT*4];
        self.print_text(&mut pixels,b"GAME OVER",self.game_over_anchor_x()?,0,letters)?;
        Ok(pixels)
    }

    fn glyph(&self, pixels: &mut [u8], packet: &GlyphPacket) {
        let corners = &packet.vertices;
        self.textured_quad(
            pixels,
            packet.page,
            [
                corners[0].x as i32,
                corners[0].y as i32,
                corners[2].x as i32,
                corners[2].y as i32,
            ],
            [corners[0].u, corners[1].u, corners[0].v, corners[2].v],
        );
    }

    fn textured_quad(&self, pixels: &mut [u8], page: i16, rect: [i32; 4], uv: [f32; 4]) {
        let Ok(page) = usize::try_from(page) else {
            return;
        };
        let Some(source) = self.pages.source_page(page) else {
            return;
        };
        let [x0, y0, x1, y1] = rect;
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let height = pixels.len() / (WIDTH * 4);
        for y in y0.max(0)..y1.min(height as i32) {
            let v = uv[2] + (uv[3] - uv[2]) * ((y - y0) as f32 + 0.5) / (y1 - y0) as f32;
            let sy = (v * 256.0).floor().clamp(0.0, 255.0) as usize;
            for x in x0.max(0)..x1.min(WIDTH as i32) {
                let u = uv[0] + (uv[1] - uv[0]) * ((x - x0) as f32 + 0.5) / (x1 - x0) as f32;
                let sx = (u * 256.0).floor().clamp(0.0, 255.0) as usize;
                let word = source[sy * 256 + sx];
                if word != 0 {
                    let at = (y as usize * WIDTH + x as usize) * 4;
                    pixels[at..at + 4].copy_from_slice(&pc_rgb555_rgba(word));
                }
            }
        }
    }

    /// Original 00449ad0 displays health separately from actor health and
    /// moves the displayed value by four source points each game tick.
    pub fn frame(
        &self,
        health: i16,
        displayed: i16,
        maximum: i16,
        lives: i32,
        score: i32,
        target: Option<&TargetHud<'_>>,
    ) -> Result<Vec<u8>, String> {
        self.frame_for_player(
            PcPlayerCharacter::Hawk,
            health,
            displayed,
            maximum,
            lives,
            score,
            target,
        )
    }

    ///449AD0 reads the selected actor's name and4463C0 reads that actor's
    ///maximum health directly. No character-specific rescaling belongs here.
    pub fn frame_for_player(
        &self,
        character: PcPlayerCharacter,
        health: i16,
        displayed: i16,
        maximum: i16,
        lives: i32,
        score: i32,
        target: Option<&TargetHud<'_>>,
    ) -> Result<Vec<u8>, String> {
        self.player_with_letters(character, health, displayed, maximum, lives, score, target, None)
    }

    pub(crate) fn player_with_letters(
        &self,
        character: PcPlayerCharacter,
        health: i16,
        displayed: i16,
        maximum: i16,
        lives: i32,
        score: i32,
        target: Option<&TargetHud<'_>>,
        mut letters: Lettering<'_>,
    ) -> Result<Vec<u8>, String> {
        let mut pixels = vec![0; WIDTH * HEIGHT * 4];
        self.print_text(&mut pixels, character.resources().hud_name.as_bytes(), 16, 16, letters.as_deref_mut())?;
        let score_text = format_score(score)?;
        let packets = numeric_packets(
            &score_text,
            self.score_x[character.index()],
            16,
            0,
            false,
            &self.descriptors,
            &self.widths,
            &self.score_advances,
        )?;
        self.print_packets(&mut pixels, &score_text, &packets, letters.as_deref_mut());
        let side = HudSide::Primary;
        let (x, y) = side.player_bar();
        self.paint_health_at(&mut pixels, character.index() as i16, health, displayed, maximum, x, y, side)?;
        self.print_text(&mut pixels, b"x", 115, 25, letters.as_deref_mut())?;
        self.print_text(&mut pixels, lives.to_string().as_bytes(), 128, 25, letters.as_deref_mut())?;
        if let Some(target) = target.filter(|target| target.health > 0) {
            self.print_text(&mut pixels, target.name.as_bytes(), 16, 36, letters)?;
            self.paint_health(
                &mut pixels,
                target.kind,
                target.health,
                target.displayed_health,
                target.maximum_health,
                46,
            )?;
        }
        Ok(pixels)
    }

    fn right_text_width(&self,text:&[u8])->Result<i32,String>{
        text.iter().try_fold(0,|width,&byte|{
            if matches!(byte,b' '|b'?'){return Ok(width+6)}
            let index=if byte<b'A'{i32::from(byte)-0x16}else{i32::from(byte)-0x41};
            let advance=self.right_widths.get(usize::try_from(index).map_err(|_|"right HUD glyph index negative")?)
                .ok_or("right HUD glyph width absent")?;
            Ok(width+1+i32::from(*advance))
        })
    }
    pub(crate) fn secondary_title_anchors(&self,character:PcPlayerCharacter,score:i32)->Result<HudTitleAnchors,String>{
        let name_x=314-self.right_text_width(character.resources().hud_name.as_bytes())?;
        let score_x=name_x-self.right_text_width(&format_score(score)?)?-10;
        Ok(HudTitleAnchors{name_x,score_x})
    }
    ///Actual449AD0 secondary name/score/lives/bar/target calls. Do not mirror
    ///the completed primary bitmap: its anchors, UVs and color order differ.
    pub fn frame_for_side(&self,side:HudSide,character:PcPlayerCharacter,health:i16,displayed:i16,
        maximum:i16,lives:i32,score:i32,target:Option<&TargetHud<'_>>)->Result<Vec<u8>,String>{
        if side==HudSide::Primary{return self.frame_for_player(character,health,displayed,maximum,lives,score,target)}
        let mut pixels=vec![0;WIDTH*HEIGHT*4];
        self.text(&mut pixels,"x",294,25)?;
        let after_label=294+i32::from(self.widths[glyph_index(b'x')])+1;
        self.text(&mut pixels,&lives.to_string(),after_label,25)?;
        let name=character.resources().hud_name;
        let HudTitleAnchors{name_x,score_x}=self.secondary_title_anchors(character,score)?;
        self.text(&mut pixels,name,name_x,16)?;
        let score_text=format_score(score)?;
        for packet in numeric_packets(&score_text,score_x,16,0,false,&self.descriptors,&self.widths,&self.score_advances)?{
            self.glyph(&mut pixels,&packet);
        }
        let (x, y) = side.player_bar();
        self.paint_health_at(&mut pixels, character.index() as i16, health, displayed, maximum, x, y, side)?;
        if let Some(target)=target.filter(|t|t.health>0){
            self.text(&mut pixels,target.name,314-self.right_text_width(target.name.as_bytes())?,36)?;
            self.paint_health_at(&mut pixels,target.kind,target.health,target.displayed_health,target.maximum_health,304,46,side)?;
        }
        Ok(pixels)
    }
    pub fn ammo_strip_for_side(&self,side:HudSide,held:HeldAmmoHud)->Result<Vec<u8>,String>{
        if side==HudSide::Primary{return self.ammo_strip(held)}
        let mut pixels=vec![0;WIDTH*AMMO_HEIGHT*4];
        if let Some(uses)=held.right.filter(|item|item.model_id!=0x1f9).and_then(|item|ammo_uses(item,true)){
            self.ammo_count(&mut pixels,224,uses)?;
        }
        if let Some(uses)=held.left.and_then(|item|ammo_uses(item,false)){self.ammo_count(&mut pixels,224,uses)?;}
        Ok(pixels)
    }

    /// `00449ad0` draws the first player's right and left item counters in
    /// that order at (16, 200). The second player uses (224, 200); this
    /// Solo wrapper retains its existing primary-only call.
    pub fn ammo_strip(&self, held: HeldAmmoHud) -> Result<Vec<u8>, String> {
        self.ammo_with_letters(held, None)
    }

    pub(crate) fn ammo_with_letters(&self, held: HeldAmmoHud, mut letters: Lettering<'_>) -> Result<Vec<u8>, String> {
        let mut pixels = vec![0; WIDTH * AMMO_HEIGHT * 4];
        // The PC checks each actor hand link, then reads the signed item
        // use count at +0x16 and renders with GAMEFONT.PDT.
        if let Some(uses) = held.right.and_then(|item| ammo_uses(item, true)) {
            self.print_ammo(&mut pixels, 16, uses, letters.as_deref_mut())?;
        }
        if let Some(uses) = held.left.and_then(|item| ammo_uses(item, false)) {
            self.print_ammo(&mut pixels, 16, uses, letters)?;
        }
        Ok(pixels)
    }

    fn ammo_count(&self, pixels: &mut [u8], x: i32, uses: i16) -> Result<(), String> {
        self.print_ammo(pixels, x, uses, None)
    }

    fn print_ammo(&self, pixels: &mut [u8], x: i32, uses: i16, mut letters: Lettering<'_>) -> Result<(), String> {
        self.print_text(pixels, b"AMMO", x, 0, letters.as_deref_mut())?;
        let after_label = "AMMO".bytes().try_fold(x, |at, ascii| {
            self.widths
                .get(glyph_index(ascii))
                .map(|width| at + i32::from(*width) + 1)
                .ok_or_else(|| "AMMO glyph width exceeds PC table".to_owned())
        })?;
        // 00449c22..00449c67 stores exactly one glyph for <=9, otherwise
        // the low bytes of the quotient and remainder glyphs. It never
        // formats a third digit, even when the signed count exceeds 99.
        self.print_text(pixels, &ammo_digits(uses), after_label, 0, letters)
    }

    fn paint_health(
        &self,
        pixels: &mut [u8],
        kind: i16,
        health: i16,
        displayed: i16,
        maximum: i16,
        y: i16,
    ) -> Result<(), String> {
        self.paint_health_at(pixels,kind,health,displayed,maximum,16,y,HudSide::Primary)
    }
    fn paint_health_at(&self,pixels:&mut[u8],kind:i16,health:i16,displayed:i16,maximum:i16,x:i16,y:i16,side:HudSide)->Result<(),String>{
        let descriptor = self
            .descriptors
            .get(118)
            .ok_or("GAMEFONT health cell missing")?;
        let input=HealthInput {
            kind,
            health,
            displayed_health: displayed,
            maximum_health: maximum,
            flash: false,
            x,
            y,
            scale_x: 1.0,
            scale_y: 1.0,
            descriptor_uv: descriptor.uv,
            descriptor_width: descriptor.width,
            descriptor_height: descriptor.height,
            descriptor_flags: descriptor.flags as u16,
            descriptor_page: descriptor.page,
        };
        let draws=match side{HudSide::Primary=>health_draws(input),HudSide::Secondary=>health_draws_right(input)};
        for draw in draws {
            let vertices = &draw.vertices;
            let rect = [
                vertices[0].x as i32,
                vertices[0].y as i32,
                vertices[2].x as i32,
                vertices[2].y as i32,
            ];
            if draw.page >= 0 {
                self.textured_quad(
                    pixels,
                    draw.page,
                    rect,
                    [vertices[0].u, vertices[1].u, vertices[0].v, vertices[2].v],
                );
            } else {
                let [x0, y0, x1, y1] = rect;
                for y in y0.max(0)..y1.min(HEIGHT as i32) {
                    for x in x0.max(0)..x1.min(WIDTH as i32) {
                        let t = (x - x0) as f32 / (x1 - x0).max(1) as f32;
                        let left = vertices[0].diffuse;
                        let right = vertices[1].diffuse;
                        let channel = |shift| {
                            let a = ((left >> shift) & 0xff_u32) as f32;
                            let b = ((right >> shift) & 0xff_u32) as f32;
                            (a + (b - a) * t).round() as u8
                        };
                        let at = (y as usize * WIDTH + x as usize) * 4;
                        pixels[at..at + 4].copy_from_slice(&[
                            channel(16),
                            channel(8),
                            channel(0),
                            255,
                        ]);
                    }
                }
            }
        }
        Ok(())
    }
}

fn ammo_uses(item: HeldItemHud, right: bool) -> Option<i16> {
    let eligible = if right {
        matches!(item.model_id, 0x203 | 0x1f9 | 0x1fa | 0x1f3..=0x1f7)
    } else {
        matches!(item.model_id, 0x203 | 0x1f8)
    };
    eligible.then_some(item.uses)
}

fn ammo_digits(uses: i16) -> Vec<u8> {
    if uses <= 9 {
        vec![(uses as u8).wrapping_add(b'0')]
    } else {
        vec![
            ((uses / 10) as u8).wrapping_add(b'0'),
            ((uses % 10) as u8).wrapping_add(b'0'),
        ]
    }
}




