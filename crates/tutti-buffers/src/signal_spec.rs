//! [`SignalSpec`], the channels and sample rate of a signal.

use crate::ChannelMap;
use tutti_units::SampleRate;

/// What a signal's channels are, and how many frames it has per second.
///
/// A file header and a device's settings both carry these two facts. Add a
/// [`SampleFormat`](crate::SampleFormat) to describe a whole audio stream.
///
/// # Examples
///
/// ```
/// use tutti_buffers::{ChannelMap, SignalSpec};
/// use tutti_units::SampleRate;
///
/// let spec = SignalSpec::new(ChannelMap::STEREO, SampleRate::HZ_48000);
/// assert_eq!(spec.channels.channels().count(), 2);
/// assert_eq!(spec.sample_rate, SampleRate::HZ_48000);
/// ```
///
/// It implements `PartialEq` but not `Eq` or `Hash`, because [`SampleRate`] is a float.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SignalSpec {
    /// What each channel is.
    pub channels: ChannelMap,
    /// The number of frames per second.
    pub sample_rate: SampleRate,
}

impl SignalSpec {
    /// Creates a spec from a channel map and a sample rate.
    ///
    /// See [`SignalSpec`](Self#examples) for an example.
    #[must_use]
    pub const fn new(channels: ChannelMap, rate: SampleRate) -> Self {
        Self {
            channels,
            sample_rate: rate,
        }
    }
}
