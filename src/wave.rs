//! [`Wave`]: a resident, planar, multichannel sample buffer, and [`AnyWave`], one of any format.

use crate::{
    BufferError, ChannelLayout, ChannelSet, ChannelTopology, Float, Interleaved, Mono, MonoMut,
    Placement, Planes, PlanesMut, Sample, SampleFormat,
};
use alloc::collections::TryReserveError;
use alloc::vec;
use alloc::vec::Vec;
use core::any::Any;
use tutti_units::{Db, SampleRate, Samples, Seconds};

/// Multichannel audio held in memory, one `Vec<S>` per channel.
///
/// What a sampler plays and what a file decoder reads into. Planar
/// rather than interleaved because its consumers index it by `(channel,
/// frame)`; [`planes`](Self::planes) and [`channel`](Self::channel) give the
/// views of it, and [`append`](Self::append) takes interleaved frames in. Every
/// channel has the same length, [`len`](Self::len). The sample rate is carried
/// as data; nothing here resamples.
///
/// Indexing methods ([`channel`](Self::channel), [`at`](Self::at),
/// [`set`](Self::set), ...) panic on an out-of-range channel or frame, like
/// slice indexing.
///
/// # Examples
///
/// ```
/// use tutti_buffers::{Interleaved, Wave};
/// use tutti_units::{SampleRate, Samples};
/// use tutti_buffers::ChannelLayout;
///
/// let mut wave = Wave::<f32>::new(ChannelLayout::STEREO, SampleRate::HZ_48000);
/// wave.append(Interleaved::new(&[0.5, -0.5, 0.25, -0.25], ChannelLayout::STEREO)?)?;
/// assert_eq!(wave.len(), Samples::new(2));
/// assert_eq!(wave.channel(1).samples(), &[-0.5, -0.25]);
/// # Ok::<(), tutti_buffers::BufferError>(())
/// ```
#[derive(Clone)]
pub struct Wave<S: Sample = f32> {
    /// One vector per channel, all of length `len`.
    vec: Vec<Vec<S>>,
    /// The rate the samples were recorded at. Nothing here resamples.
    sample_rate: SampleRate,
    /// Length in frames. 0 if there are no channels.
    len: Samples,
    /// Which speaker each channel feeds, when the width has a topology (at most
    /// [`MAX_CHANNELS`](crate::MAX_CHANNELS) channels).
    topology: Option<ChannelTopology>,
    /// Whether `topology` was stated or guessed from the count.
    placement: Placement,
}

/// Two waves are equal when their samples, rate and speakers are: the
/// [`placement`](Wave::placement) says where the topology came from, not what
/// the wave is, so a wave and its WAV round trip (a stated mono against the
/// default one) are equal.
impl<S: Sample> PartialEq for Wave<S> {
    fn eq(&self, other: &Self) -> bool {
        self.sample_rate == other.sample_rate
            && self.len == other.len
            && self.topology == other.topology
            && self.vec == other.vec
    }
}

/// What a bare width is taken to mean: [`ChannelSet::default_for`].
fn default_for(layout: ChannelLayout) -> (Option<ChannelTopology>, Placement) {
    (
        ChannelSet::default_for(layout).topology(),
        Placement::Default,
    )
}

impl<S: Sample> core::fmt::Debug for Wave<S> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Wave")
            .field("sample_rate", &self.sample_rate)
            .field("len", &self.len)
            .finish_non_exhaustive()
    }
}

impl<S: Sample> Wave<S> {
    /// Creates an empty wave `layout` wide.
    pub fn new(layout: ChannelLayout, sample_rate: SampleRate) -> Self {
        Self::with_capacity(layout, sample_rate, Samples::ZERO)
    }

    /// Creates an empty wave `layout` wide, each channel with room for `capacity` frames.
    pub fn with_capacity(
        layout: ChannelLayout,
        sample_rate: SampleRate,
        capacity: Samples,
    ) -> Self {
        let (topology, placement) = default_for(layout);
        Self {
            vec: (0..layout.count())
                .map(|_| Vec::with_capacity(capacity.get()))
                .collect(),
            sample_rate,
            len: Samples::ZERO,
            topology,
            placement,
        }
    }

    /// Creates an empty wave whose channels feed the speakers of `topology`,
    /// one channel per speaker, with a [`Stated`](Placement::Stated) placement.
    ///
    /// [`new`](Self::new) takes a bare count, and a count is not a placement:
    /// it takes [`ChannelSet::default_for`] and reports
    /// [`Placement::Default`]. Use this when the source says more.
    pub fn with_topology(topology: ChannelTopology, sample_rate: SampleRate) -> Self {
        Self::with_placement(ChannelSet::from(topology), Placement::Stated, sample_rate)
    }

    /// Creates an empty wave of `channels`, reporting `placement` as the basis
    /// of them (a decoder whose container stated a count and no placement
    /// passes [`Placement::Default`]). A set wider than
    /// [`MAX_CHANNELS`](crate::MAX_CHANNELS) has no topology, so neither does
    /// the wave.
    pub fn with_placement(
        channels: ChannelSet,
        placement: Placement,
        sample_rate: SampleRate,
    ) -> Self {
        Self {
            vec: vec![Vec::new(); usize::from(channels.width().count())],
            sample_rate,
            len: Samples::ZERO,
            topology: channels.topology(),
            placement,
        }
    }

    /// Creates an all-zero wave `duration` seconds long, rounded to the
    /// nearest frame.
    ///
    /// A [`Seconds`] is an `f64`, so a frame count in a long file stays exact.
    ///
    /// # Panics
    ///
    /// If `layout` is empty and the duration rounds to at least one frame.
    pub fn zero(
        layout: ChannelLayout,
        sample_rate: SampleRate,
        duration: impl Into<Seconds>,
    ) -> Self {
        let length = duration.into().to_samples(sample_rate).get();
        assert!(layout.count() > 0 || length == 0);
        let (topology, placement) = default_for(layout);
        Self {
            vec: vec![vec![S::SILENCE; length]; usize::from(layout.count())],
            sample_rate,
            len: Samples::new(length),
            topology,
            placement,
        }
    }

    /// Creates a wave holding a copy of `planes`, one channel per plane, with
    /// the default layout for that width.
    pub fn from_planes(sample_rate: SampleRate, planes: Planes<'_, S>) -> Self {
        let (topology, placement) = default_for(planes.layout());
        Self {
            vec: planes.iter().map(|p| p.samples().to_vec()).collect(),
            sample_rate,
            len: planes.frames(),
            topology,
            placement,
        }
    }

    /// Creates a mono wave holding a copy of `samples`.
    pub fn from_mono(sample_rate: SampleRate, samples: Mono<'_, S>) -> Self {
        let (topology, placement) = default_for(ChannelLayout::MONO);
        Self {
            vec: vec![samples.samples().to_vec()],
            sample_rate,
            len: samples.frames(),
            topology,
            placement,
        }
    }

    /// Creates a wave holding the frames of `block`, deinterleaved, with the
    /// default layout for its width.
    pub fn from_interleaved(sample_rate: SampleRate, block: Interleaved<'_, S>) -> Self {
        let mut wave = Self::with_capacity(block.layout(), sample_rate, block.frames());
        // A new wave is the block's width, the one thing `append` refuses.
        let appended = wave.append(block);
        debug_assert!(appended.is_ok());
        wave
    }

    /// Returns a wave of `f` applied to every sample, with the same rate, topology
    /// and length.
    ///
    /// The way to change a wave's storage format with the caller's own rule;
    /// narrowing a float wave is `wave.map(|x| x as f32)`, and widening is
    /// `Wave::<f64>::from(&wave)`.
    ///
    /// ```
    /// use tutti_buffers::{Interleaved, Wave, ChannelLayout};
    /// use tutti_units::SampleRate;
    ///
    /// let wide = Wave::from_interleaved(
    ///     SampleRate::HZ_48000,
    ///     Interleaved::new(&[0.5f64, -0.25], ChannelLayout::MONO)?,
    /// );
    /// let narrow = wide.map(|x| x as f32);
    /// assert_eq!(narrow.channel(0).samples(), &[0.5f32, -0.25]);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    pub fn map<T: Sample>(&self, mut f: impl FnMut(S) -> T) -> Wave<T> {
        Wave {
            vec: self
                .vec
                .iter()
                .map(|channel| channel.iter().map(|&x| f(x)).collect())
                .collect(),
            sample_rate: self.sample_rate,
            len: self.len,
            topology: self.topology,
            placement: self.placement,
        }
    }

    /// Returns which speaker each channel feeds, or `None` for a wave wider than
    /// [`MAX_CHANNELS`](crate::MAX_CHANNELS), which no topology holds (its width is
    /// [`layout`](Self::layout)).
    ///
    /// A decoded file states its own; a wave built from a count carries the
    /// assumption [`new`](Self::new) describes. Its length is
    /// [`layout`](Self::layout).
    #[inline]
    pub fn topology(&self) -> Option<ChannelTopology> {
        self.topology
    }

    /// Returns whether [`topology`](Self::topology) was stated or the default layout for
    /// the channel count.
    #[inline]
    pub fn placement(&self) -> Placement {
        self.placement
    }

    /// Returns the width, as a [`ChannelLayout`]: the length of the
    /// [`topology`](Self::topology) when it has one.
    ///
    /// # Panics
    ///
    /// Never for a wave built here, which holds at most `u16::MAX` channels
    /// ([`new`](Self::new) refuses more).
    #[inline]
    pub fn layout(&self) -> ChannelLayout {
        ChannelLayout::try_from(self.vec.len()).expect("a wave has at most u16::MAX channels")
    }

    /// Returns the channels as one value: the [`topology`](Self::topology)
    /// when the wave has one, else its width as unassigned channels.
    #[must_use]
    pub fn channel_set(&self) -> ChannelSet {
        self.topology
            .map_or_else(|| ChannelSet::unassigned(self.layout()), ChannelSet::from)
    }

    /// Returns the rate the samples were recorded at.
    #[inline]
    pub fn sample_rate(&self) -> SampleRate {
        self.sample_rate
    }

    /// Returns one channel.
    ///
    /// # Panics
    ///
    /// If `channel` is not below [`layout`](Self::layout).
    #[inline]
    #[must_use]
    pub fn channel(&self, channel: usize) -> Mono<'_, S> {
        Mono::new(&self.vec[channel])
    }

    /// Returns one channel, mutably. The length cannot change through this.
    ///
    /// # Panics
    ///
    /// If `channel` is not below [`layout`](Self::layout).
    #[inline]
    #[must_use]
    pub fn channel_mut(&mut self, channel: usize) -> MonoMut<'_, S> {
        MonoMut::new(&mut self.vec[channel])
    }

    /// Returns every channel as one view: empty (and of no width) for a wave
    /// with no channels.
    #[inline]
    #[must_use]
    pub fn planes(&self) -> Planes<'_, S> {
        if self.vec.is_empty() {
            return Planes::default();
        }
        Planes::from_vecs(&self.vec).unwrap_or_default()
    }

    /// Returns every channel as one mutable view: empty for a wave with no
    /// channels. The length cannot change through this.
    #[inline]
    #[must_use]
    pub fn planes_mut(&mut self) -> PlanesMut<'_, '_, S> {
        if self.vec.is_empty() {
            return PlanesMut::default();
        }
        PlanesMut::from_vecs(&mut self.vec).unwrap_or_default()
    }

    /// Returns the sample at frame `index` of `channel`.
    #[inline]
    pub fn at(&self, channel: usize, index: usize) -> S {
        self.vec[channel][index]
    }

    /// Overwrites the sample at frame `index` of `channel`.
    #[inline]
    pub fn set(&mut self, channel: usize, index: usize, value: S) {
        self.vec[channel][index] = value;
    }

    /// Appends the frames of `block`, a one-frame view being one frame.
    ///
    /// # Errors
    ///
    /// [`BufferError::WidthMismatch`] if `block` is not [`layout`](Self::layout)
    /// wide. Nothing is appended then.
    pub fn append(&mut self, block: Interleaved<'_, S>) -> Result<(), BufferError> {
        self.check_width(block.layout())?;
        let old = self.len;
        let new = old + block.frames();
        for channel in &mut self.vec {
            channel.resize(new.get(), S::SILENCE);
        }
        let mut planes = self.planes_mut();
        planes.slice_mut(old..new).deinterleave_from(block)?;
        self.len = new;
        Ok(())
    }

    /// Appends the frames of `planes`, plane `c` to channel `c`.
    ///
    /// # Errors
    ///
    /// As [`append`](Self::append).
    pub fn append_planes(&mut self, planes: Planes<'_, S>) -> Result<(), BufferError> {
        self.check_width(planes.layout())?;
        for (channel, plane) in self.vec.iter_mut().zip(planes) {
            channel.extend_from_slice(plane.samples());
        }
        self.len += planes.frames();
        Ok(())
    }

    /// Reserves room for `frames` more frames in every channel.
    pub fn reserve(&mut self, frames: Samples) {
        for channel in &mut self.vec {
            channel.reserve_exact(frames.get());
        }
    }

    /// Reserves room for `frames` more frames in every channel, or reports that
    /// the allocator refused: the way to size a wave from a caller's duration,
    /// where [`reserve`](Self::reserve) would abort the process.
    ///
    /// # Errors
    ///
    /// [`TryReserveError`] when a channel cannot hold them. The channels
    /// reserved before the failing one keep their room.
    pub fn try_reserve(&mut self, frames: Samples) -> Result<(), TryReserveError> {
        for channel in &mut self.vec {
            channel.try_reserve_exact(frames.get())?;
        }
        Ok(())
    }

    fn check_width(&self, got: ChannelLayout) -> Result<(), BufferError> {
        if self.vec.len() == usize::from(got.count()) {
            return Ok(());
        }
        Err(BufferError::WidthMismatch {
            src: got,
            dst: self.layout(),
        })
    }

    /// Returns the length in frames.
    #[inline]
    #[must_use]
    pub fn len(&self) -> Samples {
        self.len
    }

    /// Returns whether the wave holds no frames.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len == Samples::ZERO
    }

    /// Returns the duration, exact to the frame for the reason
    /// [`zero`](Self::zero) gives.
    #[inline]
    pub fn duration(&self) -> Seconds {
        Seconds::new(self.len.get() as f64 / self.sample_rate.get())
    }
}

impl<S: Float> Wave<S> {
    /// Multiplies every sample by `gain`: the apply half of a measure-then-apply
    /// normalization.
    pub fn apply_gain(&mut self, gain: Db) {
        let scale = S::from_unit(gain.to_amplitude());
        for sample in self.vec.iter_mut().flatten() {
            *sample *= scale;
        }
    }
}

/// Widening is exact: every sample is the `f32` as an `f64`, with the same
/// rate, topology and length. There is no `From` that narrows; that is
/// [`Wave::map`] with the caller's cast.
impl From<&Wave<f32>> for Wave<f64> {
    fn from(wave: &Wave<f32>) -> Self {
        wave.map(f64::from)
    }
}

/// The sample format of an [`AnyWave`] was not the one asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the wave holds {found:?} samples, not {expected:?}")]
pub struct TryFromAnyWaveError {
    /// The format asked for.
    pub expected: SampleFormat,
    /// The format the wave holds.
    pub found: SampleFormat,
}

/// `wave` as a `Wave<S>` when `T` and `S` are one type, else `wave` back.
fn same_format<T: Sample, S: Sample>(wave: Wave<T>) -> Result<Wave<S>, Wave<T>> {
    let mut held = Some(wave);
    if let Some(same) = (&mut held as &mut dyn Any).downcast_mut::<Option<Wave<S>>>()
        && let Some(wave) = same.take()
    {
        return Ok(wave);
    }
    match held {
        Some(wave) => Err(wave),
        None => unreachable!("a failed downcast leaves the stored wave in place"),
    }
}

macro_rules! any_wave {
    ($($variant:ident($t:ty)),* $(,)?) => {
        /// A [`Wave`] in whichever [`SampleFormat`] it was made in: the one answer for a
        /// format chosen at run time, such as the format a file holds its samples in.
        ///
        /// There is one variant per format. [`format`](Self::format) names it,
        /// `Wave::<S>::try_from` takes the wave back when the format is `S`, and
        /// [`into_wave`](Self::into_wave) converts to any `S` by the rule in [`Sample`].
        ///
        /// ```
        /// use tutti_buffers::{AnyWave, ChannelLayout, SampleFormat, Wave};
        /// use tutti_units::SampleRate;
        ///
        /// let any = AnyWave::from(Wave::<f32>::new(ChannelLayout::STEREO, SampleRate::HZ_48000));
        /// assert_eq!(any.format(), SampleFormat::F32);
        /// assert!(Wave::<f32>::try_from(any.clone()).is_ok());
        /// assert!(Wave::<i16>::try_from(any.clone()).is_err());
        /// assert_eq!(any.into_wave::<i16>().layout(), ChannelLayout::STEREO);
        /// ```
        #[derive(Clone, Debug, PartialEq)]
        #[non_exhaustive]
        pub enum AnyWave {
            $(
                #[doc = concat!("A wave of `", stringify!($t), "` samples.")]
                $variant(Wave<$t>),
            )*
        }

        impl AnyWave {
            /// The format the samples are held in.
            #[must_use]
            pub const fn format(&self) -> SampleFormat {
                match self { $(Self::$variant(_) => <$t as Sample>::FORMAT,)* }
            }

            /// The width.
            #[must_use]
            pub fn layout(&self) -> ChannelLayout {
                match self { $(Self::$variant(w) => w.layout(),)* }
            }

            /// The length in frames.
            #[must_use]
            pub fn frames(&self) -> Samples {
                match self { $(Self::$variant(w) => w.len(),)* }
            }

            /// The sample rate.
            #[must_use]
            pub fn sample_rate(&self) -> SampleRate {
                match self { $(Self::$variant(w) => w.sample_rate(),)* }
            }

            /// Which speaker each channel feeds: [`Wave::channel_set`].
            #[must_use]
            pub fn channel_set(&self) -> ChannelSet {
                match self { $(Self::$variant(w) => w.channel_set(),)* }
            }

            /// The wave as `S`. When the format is `S` the wave itself is returned,
            /// moved with no copy; any other format is converted into a new wave, each
            /// sample by [`Sample::convert_to`], with one copy. The rate, speakers and
            /// length stay.
            #[must_use]
            pub fn into_wave<S: Sample>(self) -> Wave<S> {
                match self {
                    $(Self::$variant(w) => match same_format::<$t, S>(w) {
                        Ok(w) => w,
                        Err(w) => w.map(Sample::convert_to::<S>),
                    },)*
                }
            }
        }

        $(
            impl From<Wave<$t>> for AnyWave {
                fn from(wave: Wave<$t>) -> Self {
                    Self::$variant(wave)
                }
            }

            /// The exact-format take: `Err` when the wave holds another format. Converting
            /// is [`AnyWave::into_wave`].
            impl TryFrom<AnyWave> for Wave<$t> {
                type Error = TryFromAnyWaveError;

                fn try_from(any: AnyWave) -> Result<Self, TryFromAnyWaveError> {
                    match any {
                        AnyWave::$variant(wave) => Ok(wave),
                        other => Err(TryFromAnyWaveError {
                            expected: <$t as Sample>::FORMAT,
                            found: other.format(),
                        }),
                    }
                }
            }
        )*
    };
}

any_wave!(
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
