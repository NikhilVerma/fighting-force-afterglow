//! Source actor-controller membership from actual418F00's C73600 table.
//! This classifies the shared callback family, not implementation admission.
//! Special callbacks may delegate433780 but are not silently reclassified.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum OrdinaryActorFamily{Common,Mounted}
pub fn family(kind:i16)->Option<OrdinaryActorFamily>{
 match kind{
  5|6|7|8|9|10|11|13|18|19|20|21|22|23|24|25|26|27|29|30|31|32|33|34|35|36|37|38|39|40|41|42|43|47|49|52|53=>Some(OrdinaryActorFamily::Common),
  44|45|46=>Some(OrdinaryActorFamily::Mounted),
  _=>None,
 }
}
