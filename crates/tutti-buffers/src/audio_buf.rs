//! [`AudioBuf`], owned audio with its [`SignalSpec`], and [`AnyAudioBuf`], one of any format.

use crate::{
    BufferError, ChannelCount, ChannelMap, Interleaved, Origin, Planes, PlanesBuf, PlanesMut,
    Sample, SampleFormat, SignalSpec, bounds,
};
use alloc::collections::TryReserveError;
use core::any::Any;
use tutti_units::{SampleRate, Samples, Seconds};

/// A piece of audio in memory: its samples, its sample rate and what its channels are.
///
/// Use it for a decoded file or a recorded take. It is a [`PlanesBuf`] with a [`SignalSpec`]. The
/// sample rate is only recorded; nothing here resamples.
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
///
/// # Where the channel map came from
///
/// A file may say that its six channels are 5.1, or only that there are six. An [`Origin`] records
/// which of the two happened.
///
/// Two buffers are equal if their samples and specs are equal. Their origins are not compared.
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
    /// Creates an empty buffer of `channels` channels.
    ///
    /// The channel map is [`ChannelMap::default_for`] that count, marked [`Origin::Guessed`].
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{AudioBuf, ChannelCount, ChannelMap, Origin};
    /// use tutti_units::SampleRate;
    ///
    /// let audio = AudioBuf::<f32>::new(ChannelCount::STEREO, SampleRate::HZ_44100);
    /// assert_eq!(audio.spec().channels, ChannelMap::STEREO);
    /// assert_eq!(audio.origin(), Origin::Guessed);
    /// ```
    #[must_use]
    pub fn new(channels: ChannelCount, rate: SampleRate) -> Self {
        Self::with_capacity(channels, rate, Samples::ZERO)
    }

    /// Creates an empty buffer with room for `capacity` frames in every channel.
    ///
    /// # Panics
    ///
    /// Panics if the room is more than `isize::MAX` bytes.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{AudioBuf, ChannelCount};
    /// use tutti_units::{SampleRate, Samples};
    ///
    /// let take = AudioBuf::<f32>::with_capacity(ChannelCount::MONO, SampleRate::HZ_48000, Samples::new(48_000));
    /// assert!(take.is_empty()); // room for a second, nothing recorded
    /// ```
    #[must_use]
    pub fn with_capacity(channels: ChannelCount, rate: SampleRate, capacity: Samples) -> Self {
        Self::guessed(PlanesBuf::with_capacity(channels, capacity), rate)
    }

    /// Creates an empty buffer with the channels and rate of `spec`.
    ///
    /// Pass [`Origin::Guessed`] if a file gave a channel count and said nothing about speakers.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{AudioBuf, ChannelMap, Origin, SignalSpec};
    /// use tutti_units::SampleRate;
    ///
    /// let spec = SignalSpec::new(ChannelMap::STEREO, SampleRate::HZ_44100);
    /// let audio = AudioBuf::<i16>::with_spec(spec, Origin::Stated);
    /// assert_eq!((audio.spec(), audio.origin()), (spec, Origin::Stated));
    /// ```
    #[must_use]
    pub fn with_spec(spec: SignalSpec, origin: Origin) -> Self {
        Self {
            samples: PlanesBuf::new(spec.channels.channels()),
            spec,
            origin,
        }
    }

    /// Creates a buffer of silence, `duration` long, rounded to the nearest frame.
    ///
    /// A negative or NaN duration gives no frames, and so does an infinite one.
    ///
    /// # Panics
    ///
    /// Panics if `channels` is empty and there is at least one frame, or if the buffer would be
    /// more than `isize::MAX` bytes.
    ///
    /// # Examples
    ///
    /// A quarter of a second at 48 kHz is 12 000 frames:
    ///
    /// ```
    /// use tutti_buffers::{AudioBuf, ChannelCount};
    /// use tutti_units::{SampleRate, Samples, Seconds};
    ///
    /// let audio = AudioBuf::<f32>::zero(ChannelCount::STEREO, SampleRate::HZ_48000, Seconds::new(0.25));
    /// assert_eq!(audio.frames(), Samples::new(12_000));
    /// ```
    #[must_use]
    pub fn zero(channels: ChannelCount, rate: SampleRate, duration: impl Into<Seconds>) -> Self {
        let frames = duration.into().to_samples(rate);
        Self::guessed(PlanesBuf::zero(channels, frames), rate)
    }

    /// Creates a buffer from a copy of `planes`, with the default map for that channel count.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{AudioBuf, ChannelCount, ChannelMap, Planes};
    /// use tutti_units::SampleRate;
    ///
    /// let planes = Planes::new(&[0.5f32, -0.5], ChannelCount::STEREO)?;
    /// let audio = AudioBuf::from_planes(SampleRate::HZ_48000, planes);
    /// assert_eq!(audio.spec().channels, ChannelMap::STEREO);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    #[must_use]
    pub fn from_planes(rate: SampleRate, planes: Planes<'_, S>) -> Self {
        Self::guessed(PlanesBuf::from_planes(planes), rate)
    }

    /// Creates a one-channel buffer from a copy of `samples`.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{AudioBuf, ChannelMap};
    /// use tutti_units::SampleRate;
    ///
    /// let audio = AudioBuf::from_mono(SampleRate::HZ_48000, &[0.5f32]);
    /// assert_eq!(audio.spec().channels, ChannelMap::MONO);
    /// ```
    #[must_use]
    pub fn from_mono(rate: SampleRate, samples: &[S]) -> Self {
        Self::guessed(PlanesBuf::from_mono(samples), rate)
    }

    /// Creates a buffer from interleaved audio, with the default map for that channel count.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{AudioBuf, ChannelCount, Interleaved};
    /// use tutti_units::SampleRate;
    ///
    /// let samples = Interleaved::new(&[1i16, 2, 3, 4], ChannelCount::STEREO)?;
    /// let audio = AudioBuf::from_interleaved(SampleRate::HZ_48000, samples);
    /// assert_eq!(audio.as_planes().plane(0), [1, 3]);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    #[must_use]
    pub fn from_interleaved(rate: SampleRate, block: Interleaved<'_, S>) -> Self {
        Self::guessed(PlanesBuf::from_interleaved(block), rate)
    }

    /// Puts together samples, a spec and an origin.
    ///
    /// # Errors
    ///
    /// Returns [`BufferError::WidthMismatch`] if `spec` and `samples` disagree on the number of
    /// channels.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{AudioBuf, ChannelMap, Origin, PlanesBuf, SignalSpec};
    /// use tutti_units::SampleRate;
    ///
    /// let spec = SignalSpec::new(ChannelMap::STEREO, SampleRate::HZ_48000);
    /// let mono = PlanesBuf::from_mono(&[0.0f32]);
    /// assert!(AudioBuf::from_parts(mono, spec, Origin::Stated).is_err());
    /// ```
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

    /// Takes the buffer apart into its samples, spec and origin.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{AudioBuf, Origin};
    /// use tutti_units::SampleRate;
    ///
    /// let (samples, spec, origin) = AudioBuf::from_mono(SampleRate::HZ_48000, &[1i16]).into_parts();
    /// assert_eq!(samples.to_channels(), [[1]]);
    /// assert_eq!((spec.sample_rate, origin), (SampleRate::HZ_48000, Origin::Guessed));
    /// ```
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

    /// Returns a new buffer with `f` applied to every sample, keeping the spec and origin.
    ///
    /// Use it to change the number type by your own rule. To go from `f32` to `f64` there is also
    /// `From`; for the crate's conversion rule, see [`AnyAudioBuf::into_audio_buf`].
    ///
    /// # Examples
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

    /// Returns what the channels are and the sample rate.
    #[inline]
    #[must_use]
    pub const fn spec(&self) -> SignalSpec {
        self.spec
    }

    /// Returns whether the channel map was stated or guessed from the channel count.
    #[inline]
    #[must_use]
    pub const fn origin(&self) -> Origin {
        self.origin
    }

    /// Returns a view of all the audio.
    #[inline]
    #[must_use]
    pub fn as_planes(&self) -> Planes<'_, S> {
        self.samples.as_planes()
    }

    /// Returns the samples without the spec.
    #[inline]
    #[must_use]
    pub const fn planes_buf(&self) -> &PlanesBuf<S> {
        &self.samples
    }

    /// Returns the number of frames in every channel.
    #[inline]
    #[must_use]
    pub const fn frames(&self) -> Samples {
        self.samples.frames()
    }

    /// Returns `true` if the buffer has no frames.
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.samples.frames().get() == 0
    }

    /// Returns the number of channels.
    #[inline]
    #[must_use]
    pub const fn channels(&self) -> ChannelCount {
        self.samples.channels()
    }

    /// Returns a writable view of all the audio.
    ///
    /// You can change samples through it, but not the number of channels or frames.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::AudioBuf;
    /// use tutti_units::SampleRate;
    ///
    /// let mut audio = AudioBuf::from_mono(SampleRate::HZ_48000, &[0.5f32]);
    /// audio.as_planes_mut().silence();
    /// assert_eq!(audio.as_planes().plane(0), [0.0]);
    /// ```
    #[inline]
    #[must_use]
    pub fn as_planes_mut(&mut self) -> PlanesMut<'_, S> {
        self.samples.as_planes_mut()
    }

    /// Appends interleaved frames to the end.
    ///
    /// # Errors
    ///
    /// Returns [`BufferError::WidthMismatch`] if `block` has a different number of channels.
    /// Nothing is appended then.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{AudioBuf, ChannelCount, Interleaved};
    /// use tutti_units::SampleRate;
    ///
    /// let mut audio = AudioBuf::<i16>::new(ChannelCount::MONO, SampleRate::HZ_48000);
    /// audio.append(Interleaved::mono(&[1, 2]))?;
    /// assert_eq!(audio.as_planes().plane(0), [1, 2]);
    /// assert!(audio.append(Interleaved::new(&[3, 4], ChannelCount::STEREO)?).is_err());
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    pub fn append(&mut self, block: Interleaved<'_, S>) -> Result<(), BufferError> {
        self.samples.append(block)
    }

    /// Appends planar frames to the end, channel `c` to channel `c`.
    ///
    /// # Errors
    ///
    /// The same as [`append`](Self::append).
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{AudioBuf, Planes};
    /// use tutti_units::SampleRate;
    ///
    /// let mut audio = AudioBuf::from_mono(SampleRate::HZ_48000, &[1i16]);
    /// audio.append_planes(Planes::mono(&[2]))?;
    /// assert_eq!(audio.as_planes().plane(0), [1, 2]);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    pub fn append_planes(&mut self, planes: Planes<'_, S>) -> Result<(), BufferError> {
        self.samples.append_planes(planes)
    }

    /// Makes room for `frames` more frames in every channel.
    ///
    /// # Panics
    ///
    /// Panics if the new capacity is more than `isize::MAX` bytes. The program aborts if the
    /// allocator fails; use [`try_reserve`](Self::try_reserve) to handle that.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{AudioBuf, ChannelCount};
    /// use tutti_units::{SampleRate, Samples};
    ///
    /// let mut audio = AudioBuf::<f32>::new(ChannelCount::STEREO, SampleRate::HZ_48000);
    /// audio.reserve(Samples::new(48_000));
    /// assert_eq!(audio.frames(), Samples::ZERO);
    /// ```
    pub fn reserve(&mut self, frames: Samples) {
        self.samples.reserve(frames);
    }

    /// Makes room for `frames` more frames, returning an error instead of aborting.
    ///
    /// # Errors
    ///
    /// Returns [`TryReserveError`] if the capacity is too large or the allocator fails.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{AudioBuf, ChannelCount};
    /// use tutti_units::{SampleRate, Samples};
    ///
    /// let mut audio = AudioBuf::<f32>::new(ChannelCount::STEREO, SampleRate::HZ_48000);
    /// assert!(audio.try_reserve(Samples::new(usize::MAX / 2)).is_err());
    /// ```
    pub fn try_reserve(&mut self, frames: Samples) -> Result<(), TryReserveError> {
        self.samples.try_reserve(frames)
    }

    /// Returns how long the audio lasts.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::AudioBuf;
    /// use tutti_units::{SampleRate, Seconds};
    ///
    /// let audio = AudioBuf::from_mono(SampleRate::HZ_48000, &[0.0f32; 24_000]);
    /// assert_eq!(audio.duration(), Seconds::new(0.5));
    /// ```
    #[inline]
    #[must_use]
    pub fn duration(&self) -> Seconds {
        self.samples.frames().to_seconds(self.spec.sample_rate)
    }
}

/// Converts `f32` audio to `f64`. Every value is kept exactly.
///
/// To go the other way, use [`AudioBuf::map`] with a cast.
impl From<&AudioBuf<f32>> for AudioBuf<f64> {
    fn from(audio: &AudioBuf<f32>) -> Self {
        audio.map(f64::from)
    }
}

/// The error from asking an [`AnyAudioBuf`] for a number type that it does not hold.
///
/// # Examples
///
/// ```
/// use tutti_buffers::{AnyAudioBuf, AudioBuf, ChannelCount, SampleFormat};
/// use tutti_units::SampleRate;
///
/// let any = AnyAudioBuf::from(AudioBuf::<f32>::new(ChannelCount::MONO, SampleRate::HZ_48000));
/// let error = AudioBuf::<i16>::try_from(any).unwrap_err();
/// assert_eq!((error.expected, error.found), (SampleFormat::I16, SampleFormat::F32));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the buffer holds {found:?} samples, not {expected:?}")]
pub struct TryFromAnyAudioBufError {
    /// The number type that was asked for.
    pub expected: SampleFormat,
    /// The number type that the buffer holds.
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
        /// An [`AudioBuf`] whose number type is known only at run time.
        ///
        /// A decoder returns one when different files store different types. There is one variant
        /// per type.
        ///
        /// # Examples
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
            /// Returns the number type of the samples.
            #[must_use]
            pub const fn format(&self) -> SampleFormat {
                match self { $(Self::$variant(_) => <$t as Sample>::FORMAT,)* }
            }

            /// Returns the number of channels.
            #[must_use]
            pub fn channels(&self) -> ChannelCount {
                match self { $(Self::$variant(w) => w.channels(),)* }
            }

            /// Returns the number of frames.
            #[must_use]
            pub fn frames(&self) -> Samples {
                match self { $(Self::$variant(w) => w.frames(),)* }
            }

            /// Returns what the channels are and the sample rate.
            #[must_use]
            pub fn spec(&self) -> SignalSpec {
                match self { $(Self::$variant(w) => w.spec(),)* }
            }

            /// Returns the audio with samples of type `S`.
            ///
            /// If it already holds `S`, the buffer is moved out without copying. If not, each
            /// sample is converted by [`Sample::convert_to`] into a new buffer.
            ///
            /// # Examples
            ///
            /// ```
            /// use tutti_buffers::{AnyAudioBuf, AudioBuf};
            /// use tutti_units::SampleRate;
            ///
            /// let any = AnyAudioBuf::from(AudioBuf::from_mono(SampleRate::HZ_48000, &[16384i16]));
            /// let floats = any.into_audio_buf::<f32>();
            /// assert_eq!(floats.as_planes().plane(0), &[0.5]);
            /// ```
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

            /// Takes the buffer out if it holds this number type, and returns an error if not. To
            /// convert, use [`AnyAudioBuf::into_audio_buf`].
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
