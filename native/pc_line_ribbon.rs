//! Source4456D0 line presentation joins the shared448BC0 ribbon packet.
//! The caller supplies original projected XY/depth and packed endpoint widths.
use crate::{pc_projection::ProjectedPoint,pc_actor_packets::{ActorDescriptor,ActorPolygon}};
///4456D0 changes only depth by-32 before448BC0. The shared emitter writes
///78FFFFFF regardless of the packed caller color; the Jet-verified packet
///builder already implements that behavior. Positive source depths are the
///verified packet boundary; native GPU clipping handles presentation edges.
pub fn line_quad(mut first:ProjectedPoint,mut second:ProjectedPoint,widths:[i16;2],
    descriptor:ActorDescriptor,scale_x:f32)->Option<ActorPolygon>{
    first.depth=first.depth.wrapping_sub(32);second.depth=second.depth.wrapping_sub(32);
    crate::pc_jet_ribbon::ribbon_quad(first,second,widths,descriptor,scale_x)
}
