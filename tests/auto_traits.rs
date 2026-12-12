//! Every public type of `tutti-buffers` is `Send + Sync`, so a format, a layout or an owned wave
//! crosses to the audio thread and into a shared cell, and every error is an `Error` a caller can
//! box and move. A type that stops being one fails to compile here.

use tutti_buffers::{
    AmbisonicFormat, AmbisonicNormalization, AmbisonicOrder, AmbisonicOrdering, AnyWave,
    AtomicSamples, Bed, BlockMut, BlockSide, BufferError, ChannelIndex, ChannelLayout, ChannelSet,
    ChannelTopology, Clips, CopyError, Fold, FoldEnd, FoldError, FoldLevel, FoldLevels, FoldSpec,
    Frames, FramesMut, I24, InputOutput, Interleaved, InterleavedMut, MaxBlock, Mono, MonoMut,
    Placement, PlaneIter, PlaneIterMut, Planes, PlanesMut, SampleFormat, Speaker, Speakers,
    StereoPlanes, TopologyError, TryFromAmbisonicOrderError, TryFromAnyWaveError,
    TryFromChannelIndexError, TryFromChannelLayoutError, TryFromFloatWidthError, TryFromI24Error,
    TryFromMaxBlockError, Wave, WriteError, WriteErrorKind,
};

fn assert_send_sync<T: Send + Sync + 'static>() {}
fn assert_view_send_sync<T: Send + Sync>() {}
fn assert_error<T: core::error::Error + Send + Sync + 'static>() {}

#[test]
fn every_owned_public_type_is_send_and_sync() {
    assert_send_sync::<AmbisonicFormat>();
    assert_send_sync::<AmbisonicNormalization>();
    assert_send_sync::<AmbisonicOrder>();
    assert_send_sync::<AmbisonicOrdering>();
    assert_send_sync::<AnyWave>();
    assert_send_sync::<Bed>();
    assert_send_sync::<Clips>();
    assert_send_sync::<BlockSide>();
    assert_send_sync::<ChannelIndex>();
    assert_send_sync::<ChannelLayout>();
    assert_send_sync::<ChannelSet>();
    assert_send_sync::<ChannelTopology>();
    assert_send_sync::<Fold>();
    assert_send_sync::<FoldEnd>();
    assert_send_sync::<FoldLevel>();
    assert_send_sync::<FoldLevels>();
    assert_send_sync::<I24>();
    assert_send_sync::<MaxBlock>();
    assert_send_sync::<Placement>();
    assert_send_sync::<SampleFormat>();
    assert_send_sync::<WriteErrorKind>();
    assert_send_sync::<Speaker>();
    assert_send_sync::<Speakers>();
    assert_send_sync::<Wave<f32>>();
    assert_send_sync::<Wave<i16>>();
}

#[test]
fn every_view_is_send_and_sync() {
    assert_view_send_sync::<Mono<'_, f32>>();
    assert_view_send_sync::<MonoMut<'_, f32>>();
    assert_view_send_sync::<Interleaved<'_, f32>>();
    assert_view_send_sync::<InterleavedMut<'_, f32>>();
    assert_view_send_sync::<Planes<'_, f32>>();
    assert_view_send_sync::<PlanesMut<'_, '_, f32>>();
    assert_view_send_sync::<StereoPlanes<'_, f32>>();
    assert_view_send_sync::<InputOutput<'_, f32>>();
    assert_view_send_sync::<BlockMut<'_, '_>>();
    assert_view_send_sync::<Frames<'_, f32>>();
    assert_view_send_sync::<FramesMut<'_, f32>>();
    assert_view_send_sync::<PlaneIter<'_, f32>>();
    assert_view_send_sync::<PlaneIterMut<'_, '_, f32>>();
    assert_view_send_sync::<FoldSpec<'_>>();
    assert_view_send_sync::<AtomicSamples<'_, f32>>();
}

#[test]
fn every_error_is_an_error_a_caller_can_box() {
    assert_error::<TryFromAmbisonicOrderError>();
    assert_error::<BufferError>();
    assert_error::<TryFromChannelIndexError>();
    assert_error::<FoldError>();
    assert_error::<TryFromI24Error>();
    assert_error::<TryFromMaxBlockError>();
    assert_error::<TryFromChannelLayoutError>();
    assert_error::<TryFromFloatWidthError>();
    assert_error::<WriteError>();
    assert_error::<CopyError<core::convert::Infallible>>();
    assert_error::<TopologyError>();
    assert_error::<TryFromAnyWaveError>();
}
