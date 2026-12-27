//! Original language-file text used by PC `00432c50` menu pointer assignments.
//! `ENGLISH.WAD` is CRLF-delimited text despite its archive-like extension.

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FrontendTextCatalog {
    lines: Vec<Vec<u8>>,
}

impl FrontendTextCatalog {
    pub fn from_language_wad(bytes: &[u8]) -> Result<Self, String> {
        let lines: Vec<Vec<u8>> = bytes.split(|&byte| byte == b'\n')
            .map(|line| line.strip_suffix(b"\r").unwrap_or(line).to_vec())
            .collect();
        if lines.len() <= 83 {
            return Err("PC language file ends before menu strings".into());
        }
        Ok(Self { lines })
    }

    pub fn line(&self, index: usize) -> Option<&[u8]> {
        self.lines.get(index).map(Vec::as_slice)
    }

    /// `00432c50` installs these at `00c7ace0/ace4/ace8` for one control.
    pub fn one_control_options(&self) -> [&[u8]; 3] {
        [self.line(79).unwrap(), self.line(82).unwrap(), self.line(83).unwrap()]
    }

    /// `00432c50` installs these at `00c7acf0/acf4/acf8` for two controls.
    pub fn two_control_options(&self) -> [&[u8]; 3] {
        [self.line(79).unwrap(), self.line(80).unwrap(), self.line(82).unwrap()]
    }

    pub fn selection_title(&self, player_count: usize) -> Result<&[u8], String> {
        match player_count {
            1 => Ok(self.line(77).unwrap()),
            2 => Ok(self.line(78).unwrap()),
            _ => Err("PC selection title requires one or two players".into()),
        }
    }
}
