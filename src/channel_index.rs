//! [`ChannelIndex`]: the position of one channel within a layout.

#[cfg(doc)]
use crate::{ChannelLayout, MAX_CHANNELS};
use tutti_units::Unit;

/// The index of one channel of a layout, `0..u16::MAX`: any channel a [`ChannelLayout`]
/// can have, the widest holding `u16::MAX` channels. The range is static; whether a
/// channel is in a given layout is the layout's check, [`ChannelLayout::index`]. A bus is
/// narrower ([`MAX_CHANNELS`]), and bus-limited code refuses a width past it where the
/// width is stated, not through this type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Unit)]
#[unit(range(
    error = TryFromChannelIndexError,
    what = "a channel index below u16::MAX",
    valid = |raw| raw < u16::MAX as usize
))]
pub struct ChannelIndex(usize);
