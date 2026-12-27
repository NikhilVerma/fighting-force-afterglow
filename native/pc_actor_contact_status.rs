//!42B060 contact-effect request; actual actor fields are borrowed from owners.
///The literal PC condition is39<kind<44, not Radio39 or Cryo53.
pub fn cryo_joint_applies(kind:i16,joint:u8)->bool{joint==3&&(40..=43).contains(&kind)}
///Source writes total127, playsBA thenAC, thenORsE8mask1 and writesB0.
///This is an electrical presentation request, never an input/stun veto.
pub fn cryo_joint_contact(kind:i16,joint:u8,hit_total:&mut i16,flags:&mut u32,deadline:&mut i32,tick:i32,
 mut play:impl FnMut(i32,i32,i32),
)->bool{
 if !cryo_joint_applies(kind,joint){return false}
 *hit_total=127;play(0xba,255,0x1800);play(0xac,255,0x1800);*flags|=1;*deadline=tick.wrapping_add(20);true
}

///44E970's living completed fall renews the SAME playerB0 beforeGETUP.
pub fn living_fall_getup(deadline:&mut i32,tick:i32){*deadline=tick.wrapping_add(45);}
