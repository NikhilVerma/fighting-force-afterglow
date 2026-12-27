//! Ordered PC high-score and name-entry presentation requests.
//!
//! `0044d0b0` draws the table; `0044d200` draws name entry. Coordinates are
//! the original 320x200 text space. Rendering is owned by the front-end host.

use crate::pc_frontend_text::FrontendTextCatalog;
use crate::pc_high_scores::HighScores;
use crate::pc_menu_font::text_width;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ScoreDrawCommand {
    /// `0044d200 -> 00446eb0(0,0,320.0,256.0,0)` before its text calls.
    Clear,
    /// `00444830`, using the loaded PC GAMEFONT descriptors.
    Font { text: Vec<u8>, x: i32, y: i32 },
    /// `00444a20` with the twelve bytes at original `0046e990`.
    Gradient { text: Vec<u8>, x: i32, y: i32, palette_va: u32 },
}

const CENTER_X: i32 = 0xa0;
const SCORE_FORMAT_VA: u32 = 0x0046_efc8;
const SCORE_MARKER_VA: u32 = 0x0046_efc4;
pub const NAME_PALETTE_VA: u32 = 0x0046_e990;

fn centered(exe: &[u8], text: &[u8], y: i32) -> Result<ScoreDrawCommand, String> {
    Ok(ScoreDrawCommand::Font {
        text: text.to_vec(), x: CENTER_X - (text_width(exe, text)? >> 1), y,
    })
}

fn source_string(exe: &[u8], va: u32) -> Result<Vec<u8>, String> {
    let mut at = crate::pc_level_data::pe_offset(exe, va)?;
    let mut result = Vec::new();
    loop {
        let byte = *exe.get(at).ok_or("PC score string ends outside EXE")?;
        if byte == 0 { return Ok(result); }
        result.push(byte);
        at += 1;
    }
}

/// Original `0044d0b0` table submission. The caller presents the screen
/// behind these requests; this callback itself submits only GAMEFONT glyphs.
pub fn high_score_table(
    exe: &[u8], language: &FrontendTextCatalog, scores: &HighScores,
) -> Result<Vec<ScoreDrawCommand>, String> {
    if source_string(exe, SCORE_FORMAT_VA)? != b"%u"
        || source_string(exe, SCORE_MARKER_VA)? != b"?" {
        return Err("unexpected PC high-score format strings".into());
    }
    let title = language.line(83).ok_or("missing PC HI-SCORES text")?;
    let mut out = vec![centered(exe, title, 0x20)?];
    for (rank, row) in scores.rows().iter().enumerate() {
        let y = 0x38 + rank as i32 * 0x0e;
        let name = row.name.iter().take_while(|&&c| c != 0).copied().collect();
        out.push(ScoreDrawCommand::Font { text: name, x: 0x46, y });
        let score = row.score.to_string().into_bytes();
        let x = 0xfa - text_width(exe, &score)?;
        let mut display = score;
        if row.marker & 1 != 0 { display.push(b'?'); }
        out.push(ScoreDrawCommand::Font { text: display, x, y });
    }
    Ok(out)
}

fn wrapped_pc_prompt(exe: &[u8], text: &[u8]) -> Result<Vec<Vec<u8>>, String> {
    // `0044cfa0` wraps before the word that would take a line past 0x110.
    // The language file uses spaces between words; retain that boundary.
    let mut lines = Vec::new();
    let mut line = Vec::new();
    for word in text.split(|&byte| byte == b' ') {
        let mut candidate = line.clone();
        if !candidate.is_empty() { candidate.push(b' '); }
        candidate.extend_from_slice(word);
        if !line.is_empty() && text_width(exe, &candidate)? >= 0x111 {
            lines.push(line);
            line = word.to_vec();
        } else { line = candidate; }
    }
    if !line.is_empty() { lines.push(line); }
    Ok(lines)
}

/// One interactive frame of `0044d200`; the caller advances the original
/// `ScoreNameEntry` state and repeats these requests for its eight-frame hold.
pub fn name_entry_frame(
    exe: &[u8], language: &FrontendTextCatalog, pc_player: u8,
    score: u32, preview_name: &[u8],
) -> Result<Vec<ScoreDrawCommand>, String> {
    if pc_player > 2 { return Err("PC score-entry player must be 0, 1, or 2".into()); }
    let greeting = language.line(89 + pc_player as usize)
        .ok_or("missing PC congratulations text")?;
    let top_ten = language.line(92).ok_or("missing PC top-ten text")?;
    let prompt = language.line(93).ok_or("missing PC enter-name text")?;
    let mut out = vec![ScoreDrawCommand::Clear];
    for (index, line) in wrapped_pc_prompt(exe, greeting)?.into_iter().enumerate() {
        out.push(centered(exe, &line, 0x20 + index as i32 * 10)?);
    }
    for (index, line) in wrapped_pc_prompt(exe, top_ten)?.into_iter().enumerate() {
        out.push(centered(exe, &line, 0x40 + index as i32 * 10)?);
    }
    out.push(centered(exe, prompt, 0x70)?);
    out.push(centered(exe, score.to_string().as_bytes(), 0x58)?);
    let name: Vec<u8> = preview_name.iter().take_while(|&&c| c != 0).copied().collect();
    out.push(ScoreDrawCommand::Gradient {
        x: CENTER_X - (text_width(exe, &name)? >> 1), y: 0x90,
        text: name, palette_va: NAME_PALETTE_VA,
    });
    Ok(out)
}
