//! [`AudioBuf`], owned audio with its [`SignalSpec`], and [`AnyAudioBuf`], one of any format.

use crate::{
    BufferError, ChannelCount, ChannelMap, Interleaved, Origin, Planes, PlanesBuf, PlanesMut,
    Sample, SampleFormat, SignalSpec, bounds,
};
use alloc::collections::TryReserveError;
use core::any::Any;
use tutti_units::{SampleRate, Samples, Seconds};

/// Audio in memory with its channel map and sample rate: a [`PlanesBuf`] and a [`SignalSpec`].
///
/// Use it for a decoded file or a recorded take. The samples are the [`PlanesBuf`] it derefs to
/// ([`as_planes`](PlanesBuf::as_planes), [`frames`](PlanesBuf::frames), ...);
/// [`append`](Self::append) takes interleaved frames in. The sample rate is data only: nothing
/// here resamples.
///
/// An [`Origin`] records whether the channel map was read from a file or inferred from the
/// channel count. Two buffers compare equal when their samples and specs match; their origins
/// are ignored.
///
/// # Examples
///
/// ```
/// use tutti_buffers::{AudioBuf, ChannelCount, Interleaved};
/// use tutti_units::{SampleRate, Samples};
///
/// let mut audio = AudioBuf::<f32>::new(ChannelCount::STEREO, SampleRate::HZ_48000);
/// audio.append(Interleaved::new(&[0.5, -0.5, 0.25, -0.25], ChannelCount::STEREO)?)?;
/// assert_eq!(audio.frames(), Samples::new(2));
/// assert_eq!(audio.as_planes().plane(1), &[-0.5, -0.25]);
/// # Ok::<(), tutti_buffers::BufferError>(())
/// ```
#[derive(Clone, Debug)]
pub struct AudioBuf<S: Sample = f32> {
    samples: PlanesBuf<S>,
    spec: SignalSpec,
    origin: Origin,
}

impl<S: Sample> PartialEq for AudioBuf<S> {
    fn eq(&self, other: &Self) -> bool {
        self.spec == other.spec && self.samples == other.samples
    }
}

impl<S: Sample> AudioBuf<S> {
    /// An empty buffer of `channels` channels, its channels [`ChannelMap::default_for`] that count and
    /// reported as [`Origin::Guessed`].
    #[must_use]
    pub fn new(channels: ChannelCount, rate: SampleRate) -> Self {
        Self::with_capacity(channels, rate, Samples::ZERO)
    }

    /// An empty buffer of `channels` channels, each channel with room for `capacity` frames.
    #[must_use]
    pub fn with_capacity(channels: ChannelCount, rate: SampleRate, capacity: Samples) -> Self {
        Self::guessed(PlanesBuf::with_capacity(channels, capacity), rate)
    }

    /// An empty buffer of the channels `spec` names, reporting `origin` as the basis of them (a
    /// decoder whose container stated a count and no placement passes [`Origin::Guessed`]).
    #[must_use]
    pub fn with_spec(spec: SignalSpec, origin: Origin) -> Self {
        Self {
            samples: PlanesBuf::new(spec.channels.channels()),
            spec,
            origin,
        }
    }

    /// An all-zero buffer `duration` seconds long, rounded to the nearest frame.
    ///
    /// A [`Seconds`] is an `f64`, so a frame count in a long file stays exact. A negative or NaN
    /// duration gives no frames.
    ///
    /// # Panics
    ///
    /// If `channels` is empty and the duration rounds to at least one frame.
    ///
    /// ```
    /// use tutti_buffers::{AudioBuf, ChannelCount};
    /// use tutti_units::{SampleRate, Samples, Seconds};
    ///
    /// // 0.25 s at 48 kHz is 12 000 frames.
    /// let audio = AudioBuf::<f32>::zero(ChannelCount::STEREO, SampleRate::HZ_48000, Seconds::new(0.25));
    /// assert_eq!(audio.frames(), Samples::new(12_000));
    /// ```
    #[must_use]
    pub fn zero(channels: ChannelCount, rate: SampleRate, duration: impl Into<Seconds>) -> Self {
        let frames = duration.into().to_samples(rate);
        Self::guessed(PlanesBuf::zero(channels, frames), rate)
    }

    /// A buffer holding a copy of `planes`, one channel per plane, with the default map for
    /// that count.
    #[must_use]
    pub fn from_planes(rate: SampleRate, planes: Planes<'_, S>) -> Self {
        Self::guessed(PlanesBuf::from_planes(planes), rate)
    }

    /// A mono buffer holding a copy of `samples`.
    #[must_use]
    pub fn from_mono(rate: SampleRate, samples: &[S]) -> Self {
        Self::guessed(PlanesBuf::from_mono(samples), rate)
    }

    /// A buffer holding the frames of `block`, deinterleaved, with the default map for its
    /// count.
    #[must_use]
    pub fn from_interleaved(rate: SampleRate, block: Interleaved<'_, S>) -> Self {
        Self::guessed(PlanesBuf::from_interleaved(block), rate)
    }

    /// `samples` with the channels `spec` names and the `origin` of them.
    ///
    /// # Errors
    ///
    /// [`BufferError::WidthMismatch`] if `spec`'s channels are not as many as `samples`'.
    pub fn from_parts(
        samples: PlanesBuf<S>,
        spec: SignalSpec,
        origin: Origin,
    ) -> Result<Self, BufferError> {
        bounds::same_layout(spec.channels.channels(), samples.channels())?;
        Ok(Self {
            samples,
            spec,
            origin,
        })
    }

    /// The samples, the spec and the origin, taken apart.
    #[must_use]
    pub fn into_parts(self) -> (PlanesBuf<S>, SignalSpec, Origin) {
        (self.samples, self.spec, self.origin)
    }

    /// `samples` at `rate`, the channels [`ChannelMap::default_for`] their count.
    fn guessed(samples: PlanesBuf<S>, rate: SampleRate) -> Self {
        Self {
            spec: SignalSpec {
                channels: ChannelMap::default_for(samples.channels()),
                sample_rate: rate,
            },
            samples,
            origin: Origin::Guessed,
        }
    }

    /// A buffer of `f` applied to every sample, with the same spec, origin and length.
    ///
    /// The way to change a buffer's storage format with the caller's own rule; narrowing a
    /// float buffer is `audio.map(|x| x as f32)`, and widening is `AudioBuf::<f64>::from(&audio)`.
    ///
    /// ```
    /// use tutti_buffers::{AudioBuf, ChannelCount, Interleaved};
    /// use tutti_units::SampleRate;
    ///
    /// let wide = AudioBuf::from_interleaved(
    ///     SampleRate::HZ_48000,
    ///     Interleaved::new(&[0.5f64, -0.25], ChannelCount::MONO)?,
    /// );
    /// let narrow = wide.map(|x| x as f32);
    /// assert_eq!(narrow.as_planes().plane(0), &[0.5f32, -0.25]);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    #[must_use]
    pub fn map<T: Sample>(&self, f: impl FnMut(S) -> T) -> AudioBuf<T> {
        AudioBuf {
            samples: self.samples.map(f),
            spec: self.spec,
            origin: self.origin,
        }
    }

    /// What the channels are and the rate the samples were recorded at.
    #[inline]
    #[must_use]
    pub const fn spec(&self) -> SignalSpec {
        self.spec
    }

    /// Whether the channel map was stated or the default for the channel count.
    #[inline]
    #[must_use]
    pub const fn origin(&self) -> Origin {
        self.origin
    }

    /// Every channel as one read-only view.
    #[inline]
    #[must_use]
    pub fn as_planes(&self) -> Planes<'_, S> {
        self.samples.as_planes()
    }

    /// The samples, without the spec: the owned planar buffer.
    #[inline]
    #[must_use]
    pub const fn planes_buf(&self) -> &PlanesBuf<S> {
        &self.samples
    }

    /// The length in frames (every channel has it).
    #[inline]
    #[must_use]
    pub const fn frames(&self) -> Samples {
        self.samples.frames()
    }

    /// Returns whether there are no frames.
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.samples.frames().get() == 0
    }

    /// The channel count.
    #[inline]
    #[must_use]
    pub const fn channels(&self) -> ChannelCount {
        self.samples.channels()
    }

    /// Every channel as one writable view. The shape cannot change through it.
    #[inline]
    #[must_use]
    pub fn as_planes_mut(&mut self) -> PlanesMut<'_, S> {
        self.samples.as_planes_mut()
    }

    /// Appends the frames of `block`.
    ///
    /// # Errors
    ///
    /// [`BufferError::WidthMismatch`] if `block` is not [`channels`](PlanesBuf::channels) wide.
    /// Nothing is appended then.
    pub fn append(&mut self, block: Interleaved<'_, S>) -> Result<(), BufferError> {
        self.samples.append(block)
    }

    /// Appends the frames of `planes`, plane `c` to channel `c`.
    ///
    /// # Errors
    ///
    /// As [`append`](Self::append).
    pub fn append_planes(&mut self, planes: Planes<'_, S>) -> Result<(), BufferError> {
        self.samples.append_planes(planes)
    }

    /// Reserves room for `frames` more frames in every channel.
    ///
    /// # Panics
    ///
    /// If the new capacity exceeds `isize::MAX` bytes. Aborts if the allocator fails; use
    /// [`try_reserve`](Self::try_reserve) to handle that.
    pub fn reserve(&mut self, frames: Samples) {
        self.samples.reserve(frames);
    }

    /// Reserves room for `frames` more frames in every channel, or reports that the allocator
    /// refused.
    ///
    /// # Errors
    ///
    /// [`TryReserveError`] when the room cannot be had.
    pub fn try_reserve(&mut self, frames: Samples) -> Result<(), TryReserveError> {
        self.samples.try_reserve(frames)
    }

    /// The duration, exact to the frame.
    #[inline]
    #[must_use]
    pub fn duration(&self) -> Seconds {
        self.samples.frames().to_seconds(self.spec.sample_rate)
    }
}

/// Widening is exact: every sample is the `f32` as an `f64`, with the same spec, origin and
/// length. There is no `From` that narrows; that is [`AudioBuf::map`] with the caller's cast.
impl From<&AudioBuf<f32>> for AudioBuf<f64> {
    fn from(audio: &AudioBuf<f32>) -> Self {
        audio.map(f64::from)
    }
}

/// The error returned when an [`AnyAudioBuf`] holds a different sample format than the one asked
/// for. The fields name both.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the buffer holds {found:?} samples, not {expected:?}")]
pub struct TryFromAnyAudioBufError {
    /// The format asked for.
    pub expected: SampleFormat,
    /// The format the buffer holds.
    pub found: SampleFormat,
}

/// Takes `buf` out as an `AudioBuf<S>` when `T` and `S` are one type, leaving it in place
/// otherwise.
fn same_format<T: Sample, S: Sample>(buf: &mut Option<AudioBuf<T>>) -> Option<AudioBuf<S>> {
    (buf as &mut dyn Any)
        .downcast_mut::<Option<AudioBuf<S>>>()
        .and_then(Option::take)
}

macro_rules! any_audio_buf {
    ($($variant:ident($t:ty)),* $(,)?) => {
        /// An [`AudioBuf`] of a sample format that is known only at run time, such as the format
        /// a decoded file is stored in.
        ///
        /// There is one variant per format. [`format`](Self::format) names it,
        /// `AudioBuf::<S>::try_from` takes the buffer back when the format is `S`, and
        /// [`into_audio_buf`](Self::into_audio_buf) converts to any `S` by the rule in [`Sample`].
        ///
        /// ```
        /// use tutti_buffers::{AnyAudioBuf, AudioBuf, ChannelCount, SampleFormat};
        /// use tutti_units::SampleRate;
        ///
        /// let any = AnyAudioBuf::from(AudioBuf::<f32>::new(ChannelCount::STEREO, SampleRate::HZ_48000));
        /// assert_eq!(any.format(), SampleFormat::F32);
        /// assert!(AudioBuf::<f32>::try_from(any.clone()).is_ok());
        /// assert!(AudioBuf::<i16>::try_from(any.clone()).is_err());
        /// assert_eq!(any.into_audio_buf::<i16>().channels(), ChannelCount::STEREO);
        /// ```
        #[derive(Clone, Debug, PartialEq)]
        #[non_exhaustive]
        pub enum AnyAudioBuf {
            $(
                #[doc = concat!("An audio buffer of `", stringify!($t), "` samples.")]
                $variant(AudioBuf<$t>),
            )*
        }

        impl AnyAudioBuf {
            /// The format the samples are in.
            #[must_use]
            pub const fn format(&self) -> SampleFormat {
                match self { $(Self::$variant(_) => <$t as Sample>::FORMAT,)* }
            }

            /// The channel count.
            #[must_use]
            pub fn channels(&self) -> ChannelCount {
                match self { $(Self::$variant(w) => w.channels(),)* }
            }

            /// The length in frames.
            #[must_use]
            pub fn frames(&self) -> Samples {
                match self { $(Self::$variant(w) => w.frames(),)* }
            }

            /// What the channels are and the sample rate.
            #[must_use]
            pub fn spec(&self) -> SignalSpec {
                match self { $(Self::$variant(w) => w.spec(),)* }
            }

            /// The buffer as `S`. When the format is `S` the buffer itself is returned,
            /// moved with no copy; any other format is converted into a new buffer, each
            /// sample by [`Sample::convert_to`], with one copy. The spec, origin and
            /// length stay.
            #[must_use]
            pub fn into_audio_buf<S: Sample>(self) -> AudioBuf<S> {
                match self {
                    $(Self::$variant(w) => {
                        let mut rest = Some(w);
                        match same_format::<$t, S>(&mut rest) {
                            Some(same) => same,
                            None => rest.map_or_else(
                                || unreachable!("a failed downcast leaves the buffer in place"),
                                |w| w.map(Sample::convert_to::<S>),
                            ),
                        }
                    },)*
                }
            }
        }

        $(
            impl From<AudioBuf<$t>> for AnyAudioBuf {
                fn from(buf: AudioBuf<$t>) -> Self {
                    Self::$variant(buf)
                }
            }

            /// The exact-format take: `Err` when the buffer holds another format. Converting
            /// is [`AnyAudioBuf::into_audio_buf`].
            impl TryFrom<AnyAudioBuf> for AudioBuf<$t> {
                type Error = TryFromAnyAudioBufError;

                fn try_from(any: AnyAudioBuf) -> Result<Self, TryFromAnyAudioBufError> {
                    match any {
                        AnyAudioBuf::$variant(buf) => Ok(buf),
                        other => Err(TryFromAnyAudioBufError {
                            expected: <$t as Sample>::FORMAT,
                            found: other.format(),
                        }),
                    }
                }
            }
        )*
    };
}

any_audio_buf!(
    I8(i8),
    I16(i16),
    I24(crate::I24),
    I32(i32),
    U8(u8),
    U16(u16),
    U32(u32),
    F32(f32),
    F64(f64),
);

#[cfg(test)]
mod tests;
