//! Input and name state from the PC high-score editor `0044d200`.
//! The caller owns message pumping, drawing, and its eight-frame exit hold.

use crate::pc_level_data::pe_offset;

pub const ALPHABET: &[u8; 40] = b"#<ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789!?";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScoreNameEntry {
    pub name: [u8; 4],
    pub position: usize,
    pub selector: i32,
    pub previous_input: u32,
    pub pressed_input: u32,
    pub finished: bool,
    pub rejected_delete: bool,
    placeholder: [u8; 4],
}

impl ScoreNameEntry {
    pub fn from_exe(exe: &[u8]) -> Result<Self, String> {
        let alphabet_at = pe_offset(exe, 0x0045_e948)?;
        if exe.get(alphabet_at..alphabet_at + 40) != Some(ALPHABET.as_slice()) {
            return Err("PC name-entry alphabet differs from 0044d200".into());
        }
        let at = pe_offset(exe, 0x0046_efcc)?;
        let placeholder: [u8; 4] = exe.get(at..at + 4)
            .ok_or("short PC fallback name")?.try_into().unwrap();
        Ok(Self { name: [0; 4], position: 0, selector: 2,
            previous_input: 0, pressed_input: 0, finished: false,
            rejected_delete: false, placeholder })
    }

    /// The PC writes the highlighted glyph before polling this frame's input.
    pub fn tick(&mut self, current: u32) {
        if self.finished { return; }
        self.rejected_delete = false;
        self.name[self.position] = ALPHABET[self.selector as usize];
        if self.position < 3 { self.name[self.position + 1] = 0; }
        let edge = (current ^ self.previous_input) & current;
        self.previous_input = current;
        self.pressed_input = edge;
        if edge & 4 != 0 { self.selector -= 1; }
        if edge & 8 != 0 { self.selector += 1; }
        let span = if self.position < 3 { 40 } else { 2 };
        if self.selector < 0 { self.selector += span; }
        else if self.selector >= span { self.selector -= span; }
        if edge & 0x20 == 0 { return; }
        match self.selector {
            0 if self.position == 0 => self.rejected_delete = true,
            0 => self.position -= 1,
            1 => {
                if self.position == 0 { self.name = self.placeholder; }
                else { self.name[self.position] = 0; }
                self.finished = true;
            }
            _ => {
                self.position += 1;
                if self.position == 3 { self.selector = 1; }
            }
        }
    }
}

///Complete owned editor value, including the private fallback buffer.
///The native loader checks placeholder identity against its supplied EXE.
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct ScoreNameEntryCheckpoint {
    pub name:[u8;4],pub position:usize,pub selector:i32,
    pub previous_input:u32,pub pressed_input:u32,pub finished:bool,
    pub rejected_delete:bool,pub placeholder:[u8;4],
}
impl ScoreNameEntry {
    pub fn checkpoint_value(&self)->ScoreNameEntryCheckpoint {
        ScoreNameEntryCheckpoint{name:self.name,position:self.position,selector:self.selector,
            previous_input:self.previous_input,pressed_input:self.pressed_input,finished:self.finished,
            rejected_delete:self.rejected_delete,placeholder:self.placeholder}
    }
    pub fn from_checkpoint_value(saved:ScoreNameEntryCheckpoint)->Result<Self,String>{
        if saved.position>=4{return Err("saved score editor position exceeds four-byte name".into());}
        let span=if saved.position<3{ALPHABET.len()}else{2};
        if usize::try_from(saved.selector).ok().is_none_or(|selector|selector>=span){return Err("saved score editor selector exceeds its alphabet".into());}
        Ok(Self{name:saved.name,position:saved.position,selector:saved.selector,
            previous_input:saved.previous_input,pressed_input:saved.pressed_input,finished:saved.finished,
            rejected_delete:saved.rejected_delete,placeholder:saved.placeholder})
    }
}
