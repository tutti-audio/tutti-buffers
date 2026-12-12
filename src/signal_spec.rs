//! [`SignalSpec`], what travels with audio: its channels and its sample rate.

use crate::ChannelMap;
use tutti_units::SampleRate;

/// What a signal is, apart from its samples: what its channels are and how fast they run.
///
/// The pair every file, device and port declaration carries (symphonia's `SignalSpec`, hound's
/// `WavSpec` and cpal's `StreamConfig` hold the same two facts). A plain value: any channel
/// map goes with any rate. It is `Copy` and `PartialEq` but not `Eq` or `Hash`, since a
/// [`SampleRate`] is a float; a stream description is this plus a
/// [`SampleFormat`](crate::SampleFormat).
///
/// ```
/// use tutti_buffers::{ChannelMap, SignalSpec};
/// use tutti_units::SampleRate;
///
/// let spec = SignalSpec::new(ChannelMap::STEREO, SampleRate::HZ_48000);
/// assert_eq!(spec.channels.channels().count(), 2);
/// assert_eq!(spec.rate, SampleRate::HZ_48000);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SignalSpec {
    /// What the channels are.
    pub channels: ChannelMap,
    /// The sample rate.
    pub rate: SampleRate,
}

impl SignalSpec {
    /// The signal of `channels` at `rate`.
    #[must_use]
    pub const fn new(channels: ChannelMap, rate: SampleRate) -> Self {
        Self { channels, rate }
    }
}
