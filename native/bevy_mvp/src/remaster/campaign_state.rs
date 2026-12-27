//! Process handoff state for the PC campaign. Older handoffs omit the source
//! RNG and subway globals; live handoffs carry both together.
use crate::{campaign_route::CampaignRoute, stage41_host::SubwayCarry};

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct CampaignState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cooperative: Option<crate::local_coop::Carry>,
    ///Selected source player0..3; legacy records imply Hawk.
    #[serde(default)]
    pub selected_player:u8,
    #[serde(default, skip_serializing_if = "crate::campaign_state::difficulty_is_normal")]
    pub difficulty: crate::damage::Difficulty,
    /// Physical walkout entitlement consumed during the next stage setup.
    #[serde(default, skip_serializing_if = "crate::campaign_state::no_entry_weapon_reward")]
    pub entry_weapon_reward: bool,
    pub health: i32,
    pub bonus_tokens: i16,
    ///Raw actor+50 retained across area initialization; absent legacy records imply0.
    #[serde(default, skip_serializing_if="crate::campaign_state::zero_contact_grace")]
    pub contact_grace:u16,
    pub lives: i32,
    pub score: i32,
    pub next_life_score: i32,
    pub name_cursors: [usize; 2],
    pub route: u8,
    pub source_rng: Option<u32>,
    pub subway: Option<SubwayCarry>,
    #[serde(default)]
    pub action_metadata: Option<crate::character_visual::action_metadata::ActionMetadata>,
}

pub(crate) fn zero_contact_grace(value:&u16)->bool{*value==0}

pub(crate) fn no_entry_weapon_reward(value: &bool) -> bool { !*value }

pub(crate) fn difficulty_is_normal(value: &crate::damage::Difficulty) -> bool {
    *value == crate::damage::Difficulty::Normal
}

impl CampaignState {
    pub(crate) fn player_character(&self)->Result<fighting_force_pc_core::pc_player_character::PcPlayerCharacter,String>{
        if self.selected_player>3{return Err("campaign selected player is unsupported".into());}
        fighting_force_pc_core::pc_player_character::PcPlayerCharacter::from_index(self.selected_player as usize)
    }

    pub(crate) fn from_env(raw: &str) -> Result<Self, String> {
        if raw.trim_start().starts_with('{') {
            let state: Self = serde_json::from_str(raw).map_err(|error| format!("invalid campaign state: {error}"))?;
            state.player_character()?;
            // A retired first player with a surviving partner is a legal
            // continuation. The legacy single-player parser rejects this.
            if let Some(carry) = state.cooperative {
                carry.entry(state)?;
                CampaignRoute::from_source_byte(state.route)?;
                state.to_env()?;
                return Ok(state);
            }
            let selected_player=state.selected_player;
            let metadata = state.action_metadata;
            let difficulty = state.difficulty;
            //Validate existing scalar invariants through the legacy format.
            let mut scalars = state;
            scalars.action_metadata = None;
            //Force the legacy scalar path: preserving this JSON-only field here
            //would recursively re-enter JSON validation forever for nonzero grace.
            scalars.contact_grace = 0;
            scalars.entry_weapon_reward = false;
            scalars.selected_player=0;
            scalars.difficulty = Default::default();
            let mut validated = Self::from_env(&scalars.to_env()?)?;
            validated.action_metadata = metadata;
            validated.contact_grace = state.contact_grace;
            validated.selected_player=selected_player;
            validated.difficulty = difficulty;
            validated.entry_weapon_reward = state.entry_weapon_reward;
            return Ok(validated);
        }
        let values = raw.split(',').map(str::parse::<i64>).collect::<Result<Vec<_>, _>>()
            .map_err(|error| format!("invalid campaign state: {error}"))?;
        if !matches!(values.len(), 5 | 7 | 8 | 12 | 13) {
            return Err("campaign state needs 5, 7, 8, 12, or 13 values".into());
        }
        let pc_i32 = |index: usize, name: &str| {
            i32::try_from(values[index])
                .map_err(|_| format!("campaign {name} exceeds the PC signed field"))
        };
        let health = pc_i32(0, "health")?;
        let bonus_tokens = i16::try_from(values[1])
            .map_err(|_| "campaign bonus count exceeds the PC actor field".to_string())?;
        let lives = pc_i32(2, "lives")?;
        let score = pc_i32(3, "score")?;
        let next_life_score = pc_i32(4, "life threshold")?;
        if health <= 0 || lives <= 0 || next_life_score <= 0 {
            return Err("campaign state contains an invalid health, lives, or life threshold".into());
        }
        let name_cursors = if values.len() >= 7 {
            [
                usize::try_from(values[5])
                    .map_err(|_| "invalid first actor-name cursor in campaign state")?,
                usize::try_from(values[6])
                    .map_err(|_| "invalid second actor-name cursor in campaign state")?,
            ]
        } else {
            [0, 0]
        };
        let route = if values.len() >= 8 {
            u8::try_from(values[7]).map_err(|_| "campaign route exceeds source byte")?
        } else {
            0
        };
        CampaignRoute::from_source_byte(route)?;
        let (source_rng, subway) = if values.len() >= 12 {
            let source_rng = u32::try_from(values[8])
                .map_err(|_| "campaign RNG exceeds source unsigned dword")?;
            let countdown = pc_i32(9, "subway countdown")?;
            let acceleration = [
                i16::try_from(values[10])
                    .map_err(|_| "first subway acceleration exceeds source short")?,
                i16::try_from(values[11])
                    .map_err(|_| "second subway acceleration exceeds source short")?,
            ];
            (Some(source_rng), Some(SubwayCarry {
                countdown,
                acceleration,
                selected_side: route as i8,
                map_slot_two: if values.len() == 12 || values[12] == -1 { None }
                    else { Some(usize::try_from(values[12]).map_err(|_|"invalid retained subway map row")?) },
            }))
        } else {
            (None, None)
        };
        Ok(Self {
            cooperative: None, contact_grace:0,entry_weapon_reward:false, selected_player:0,difficulty:Default::default(),health, bonus_tokens, lives, score, next_life_score,
            name_cursors, route, source_rng, subway, action_metadata: None,
        })
    }

    pub(crate) fn to_env(self) -> Result<String, String> {
        self.player_character()?;
        let base = format!("{},{},{},{},{},{},{},{}", self.health, self.bonus_tokens,
            self.lives, self.score, self.next_life_score, self.name_cursors[0],
            self.name_cursors[1], self.route);
        let legacy: Result<String,String> = match (self.source_rng, self.subway) {
            (None, None) => Ok(base),
            (Some(rng), Some(subway)) => {
                if subway.selected_side != self.route as i8 {
                    return Err("campaign subway side differs from route byte".into());
                }
                let map_row = subway.map_slot_two.map(i64::try_from).transpose()
                    .map_err(|_|"retained subway map row exceeds handoff field")?.unwrap_or(-1);
                Ok(format!("{base},{rng},{},{},{},{map_row}", subway.countdown,
                    subway.acceleration[0], subway.acceleration[1]))
            }
            _ => Err("campaign handoff needs both RNG and subway state".into()),
        };
        let legacy = legacy?;
        if self.cooperative.is_some() || self.contact_grace!=0 || self.entry_weapon_reward || self.action_metadata.is_some() || self.selected_player!=0 || !difficulty_is_normal(&self.difficulty) {
            serde_json::to_string(&self).map_err(|error| format!("campaign encoding: {error}"))
        } else { Ok(legacy) }
    }
}






