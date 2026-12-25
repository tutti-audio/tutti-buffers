//! [`SignalSpec`], what travels with audio: its channels and its sample rate.

use crate::ChannelMap;
use tutti_units::SampleRate;

/// The channels and sample rate of an audio signal.
///
/// A file header, device configuration or port declaration holds the same two facts. Any
/// channel map goes with any rate. Combined with a [`SampleFormat`](crate::SampleFormat) it
/// describes a whole stream. `SignalSpec` is `PartialEq` but not `Eq` or `Hash`, because
/// [`SampleRate`] is a float.
///
/// ```
/// use tutti_buffers::{ChannelMap, SignalSpec};
/// use tutti_units::SampleRate;
///
/// let spec = SignalSpec::new(ChannelMap::STEREO, SampleRate::HZ_48000);
/// assert_eq!(spec.channels.channels().count(), 2);
/// assert_eq!(spec.sample_rate, SampleRate::HZ_48000);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SignalSpec {
    /// What the channels are.
    pub channels: ChannelMap,
    /// The sample rate.
    pub sample_rate: SampleRate,
}

impl SignalSpec {
    /// The signal of `channels` at `rate`.
    #[must_use]
    pub const fn new(channels: ChannelMap, rate: SampleRate) -> Self {
        Self {
            channels,
            sample_rate: rate,
        }
    }
}
