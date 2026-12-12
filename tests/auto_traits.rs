//! Every public type of `tutti-buffers` is `Send + Sync`, so a format, a layout or an owned buffer
//! crosses to the audio thread and into a shared cell, and every error is an `Error` a caller can
//! box and move. A type that stops being one fails to compile here.

use tutti_buffers::{
    AmbisonicFormat, AmbisonicNormalization, AmbisonicOrder, AmbisonicOrdering, AnyAudioBuf,
    AtomicSamples, AudioBuf, Block, BlockByWidth, BlockSide, BufferError, ChannelCount,
    ChannelIndex, ChannelMap, CopyError, FrameIter, FrameIterMut, I24, Interleaved, InterleavedBuf,
    InterleavedMut, MaxBlock, Mono, MonoMut, Origin, PlaneIter, PlaneIterMut, Planes, PlanesBuf,
    PlanesMut, SampleFormat, SignalSpec, SoundSystem, Speaker, SpeakerArrangement,
    SpeakerArrangementError, StereoPlanes, TryFromAmbisonicOrderError, TryFromAnyAudioBufError,
    TryFromChannelCountError, TryFromChannelIndexError, TryFromFloatWidthError, TryFromI24Error,
    TryFromMaxBlockError, WriteError, WriteErrorKind,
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
    assert_send_sync::<AnyAudioBuf>();
    assert_send_sync::<SoundSystem>();
    assert_send_sync::<BlockSide>();
    assert_send_sync::<ChannelIndex>();
    assert_send_sync::<ChannelCount>();
    assert_send_sync::<ChannelMap>();
    assert_send_sync::<I24>();
    assert_send_sync::<MaxBlock>();
    assert_send_sync::<Origin>();
    assert_send_sync::<SignalSpec>();
    assert_send_sync::<SampleFormat>();
    assert_send_sync::<WriteErrorKind>();
    assert_send_sync::<Speaker>();
    assert_send_sync::<SpeakerArrangement>();
    assert_send_sync::<AudioBuf<f32>>();
    assert_send_sync::<AudioBuf<i16>>();
    assert_send_sync::<PlanesBuf<f32>>();
    assert_send_sync::<InterleavedBuf<f32>>();
}

#[test]
fn every_view_is_send_and_sync() {
    assert_view_send_sync::<Mono<'_, f32>>();
    assert_view_send_sync::<MonoMut<'_, f32>>();
    assert_view_send_sync::<Interleaved<'_, f32>>();
    assert_view_send_sync::<InterleavedMut<'_, f32>>();
    assert_view_send_sync::<Planes<'_, f32>>();
    assert_view_send_sync::<PlanesMut<'_, f32>>();
    assert_view_send_sync::<StereoPlanes<'_, f32>>();
    assert_view_send_sync::<Block<'_, f32>>();
    assert_view_send_sync::<BlockByWidth<'_, '_>>();
    assert_view_send_sync::<FrameIter<'_, f32>>();
    assert_view_send_sync::<FrameIterMut<'_, f32>>();
    assert_view_send_sync::<PlaneIter<'_, f32>>();
    assert_view_send_sync::<PlaneIterMut<'_, f32>>();
    assert_view_send_sync::<AtomicSamples<'_, f32>>();
}

#[test]
fn every_error_is_an_error_a_caller_can_box() {
    assert_error::<TryFromAmbisonicOrderError>();
    assert_error::<BufferError>();
    assert_error::<TryFromChannelIndexError>();
    assert_error::<TryFromI24Error>();
    assert_error::<TryFromMaxBlockError>();
    assert_error::<TryFromChannelCountError>();
    assert_error::<TryFromFloatWidthError>();
    assert_error::<WriteError>();
    assert_error::<CopyError<core::convert::Infallible>>();
    assert_error::<SpeakerArrangementError>();
    assert_error::<TryFromAnyAudioBufError>();
}
