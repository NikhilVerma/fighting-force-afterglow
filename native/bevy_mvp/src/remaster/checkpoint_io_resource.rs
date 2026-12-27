//! Integration adapter only. Register this resource/poll system when the full
//! checkpoint decoder and shutdown controller are ready; no F5/F9 bindings here.
use super::checkpoint_io_worker::CheckpointIoWorker;
use bevy::prelude::*;
#[derive(Resource, Deref, DerefMut)]
pub(crate) struct CheckpointIo(pub(crate) CheckpointIoWorker);
pub(crate) fn poll_checkpoint_io(mut io: ResMut<CheckpointIo>) {
    io.poll();
}
