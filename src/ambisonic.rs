//! [`AmbisonicFormat`]: a spherical-harmonic channel set, as opposed to speaker feeds.

use crate::{ChannelCount, MAX_CHANNELS};
use tutti_units::Unit;

/// The order of an ambisonic signal, from 0 to 3.
///
/// An order-`n` full-sphere signal has `(n + 1)²` channels: 1 for order 0, 4 for order 1, 9 for
/// order 2 and 16 for order 3, the most a bus holds ([`MAX_CHANNELS`]). Create one with
/// `AmbisonicOrder::new`, which returns `None` above 3.
///
/// ```
/// use tutti_buffers::{AmbisonicOrder, ChannelCount};
///
/// assert_eq!(AmbisonicOrder::new(2).map(AmbisonicOrder::channels), Some(ChannelCount::from(9)));
/// assert_eq!(AmbisonicOrder::new(4), None);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Unit)]
#[cfg_attr(feature = "serde", unit(Serde))]
#[unit(range(min = 0, max = 3))]
pub struct AmbisonicOrder(u8);

// The cap on the order is the cap on a bus: third order is exactly `MAX_CHANNELS`.
const _: () = assert!(AmbisonicOrder::MAX.channels().count() == MAX_CHANNELS);

impl AmbisonicOrder {
    /// The channels of a full-sphere signal of this order, `(order + 1)²`.
    #[must_use]
    pub const fn channels(self) -> ChannelCount {
        let n = self.0 as u16 + 1;
        ChannelCount::from_count(n * n)
    }
}

/// The order in which an ambisonic signal's channels are stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum AmbisonicOrdering {
    /// Ambisonic Channel Number order, used by AmbiX: channel `n = l² + l + m`, for degree `l`
    /// and order `m`. It is defined for every [`AmbisonicOrder`].
    Acn,
    /// Furse-Malham order (`W X Y Z ...`), defined only up to third order, which is as high as
    /// [`AmbisonicOrder`] goes.
    FuMa,
}

/// How the channels of an ambisonic signal are scaled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum AmbisonicNormalization {
    /// Schmidt semi-normalised: AmbiX's scaling.
    Sn3d,
    /// Fully normalised.
    N3d,
    /// Each channel's peak value is one.
    MaxN,
    /// Furse-Malham's scaling: [`MaxN`](Self::MaxN) with `W` at -3 dB.
    FuMa,
    /// [`Sn3d`](Self::Sn3d) over the horizontal plane only.
    Sn2d,
    /// [`N3d`](Self::N3d) over the horizontal plane only.
    N2d,
}

/// An ambisonic channel set: its order, channel order and scaling.
///
/// The channel count is `(order + 1)²`.
///
/// ```
/// use tutti_buffers::{AmbisonicFormat, AmbisonicOrder, ChannelCount};
///
/// let first = AmbisonicFormat::ambix(AmbisonicOrder::new(1).unwrap());
/// assert_eq!(first.channels(), ChannelCount::QUAD);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct AmbisonicFormat {
    order: AmbisonicOrder,
    ordering: AmbisonicOrdering,
    normalization: AmbisonicNormalization,
}

impl AmbisonicFormat {
    /// A format of `order` stored in `ordering` and scaled by `normalization`.
    ///
    /// Every combination is a format: [`AmbisonicOrdering::FuMa`] is defined to third
    /// order, which [`AmbisonicOrder`] caps at, so no order refuses it.
    #[must_use]
    pub const fn new(
        order: AmbisonicOrder,
        ordering: AmbisonicOrdering,
        normalization: AmbisonicNormalization,
    ) -> Self {
        Self {
            order,
            ordering,
            normalization,
        }
    }

    /// AmbiX: ACN order, SN3D scaling.
    #[must_use]
    pub const fn ambix(order: AmbisonicOrder) -> Self {
        Self::new(order, AmbisonicOrdering::Acn, AmbisonicNormalization::Sn3d)
    }

    /// Furse-Malham B-format: FuMa order and scaling.
    #[must_use]
    pub const fn fuma(order: AmbisonicOrder) -> Self {
        Self::new(order, AmbisonicOrdering::FuMa, AmbisonicNormalization::FuMa)
    }

    /// The order.
    #[must_use]
    pub const fn order(&self) -> AmbisonicOrder {
        self.order
    }

    /// The channel order.
    #[must_use]
    pub const fn ordering(&self) -> AmbisonicOrdering {
        self.ordering
    }

    /// The scaling.
    #[must_use]
    pub const fn normalization(&self) -> AmbisonicNormalization {
        self.normalization
    }

    /// The channel count, `(order + 1)²`.
    #[must_use]
    pub const fn channels(&self) -> ChannelCount {
        self.order.channels()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_order_range_is_zero_to_third() {
        crate::contract::check_range_contract(&crate::contract::RangeContract {
            new: AmbisonicOrder::new,
            get: AmbisonicOrder::get,
            valid: &[0, 1, 2, 3],
            invalid: &[4, 7, 255],
        });
    }

    /// An order `n` signal has `(n + 1)²` spherical harmonics: 1, 4, 9, 16.
    #[test]
    fn the_width_is_the_square_of_order_plus_one() {
        for (order, width) in [(0u8, 1u16), (1, 4), (2, 9), (3, 16)] {
            let f = AmbisonicFormat::ambix(AmbisonicOrder::new(order).unwrap());
            assert_eq!(f.channels().count(), usize::from(width));
        }
    }

    #[test]
    fn the_two_named_formats_state_their_conventions() {
        let ambix = AmbisonicFormat::ambix(AmbisonicOrder::new(2).unwrap());
        assert_eq!(ambix.ordering(), AmbisonicOrdering::Acn);
        assert_eq!(ambix.normalization(), AmbisonicNormalization::Sn3d);
        let fuma = AmbisonicFormat::fuma(AmbisonicOrder::new(1).unwrap());
        assert_eq!(fuma.ordering(), AmbisonicOrdering::FuMa);
        assert_eq!(fuma.normalization(), AmbisonicNormalization::FuMa);
        assert_eq!(fuma.order(), AmbisonicOrder::new(1).unwrap());
    }

    #[cfg(feature = "serde")]
    #[test]
    fn a_format_serializes_with_its_order_as_a_bare_number_and_refuses_a_fourth() {
        let f = AmbisonicFormat::ambix(AmbisonicOrder::new(3).unwrap());
        crate::contract::check_round_trip(
            &f,
            r#"{"order":3,"ordering":"Acn","normalization":"Sn3d"}"#,
        );
        assert!(
            serde_json::from_str::<AmbisonicFormat>(
                r#"{"order":4,"ordering":"Acn","normalization":"Sn3d"}"#
            )
            .is_err()
        );
    }
}
