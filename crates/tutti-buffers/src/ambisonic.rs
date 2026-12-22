//! [`AmbisonicFormat`]: a spherical-harmonic channel set, as opposed to speaker feeds.

use crate::{ChannelCount, MAX_CHANNELS};
use tutti_units::Unit;

/// The order of an ambisonic signal, from 0 to 7.
///
/// An order-`n` full-sphere signal has `(n + 1)²` channels: 1 for order 0, 4 for order 1, 16
/// for order 3 and 64 for order 7, the most a bus holds ([`MAX_CHANNELS`]). Create one with
/// `AmbisonicOrder::new`, which returns `None` above 7.
///
/// ```
/// use tutti_buffers::{AmbisonicOrder, ChannelCount};
///
/// assert_eq!(AmbisonicOrder::new(2).map(AmbisonicOrder::channels), Some(ChannelCount::from(9)));
/// assert_eq!(AmbisonicOrder::new(7).map(AmbisonicOrder::channels), Some(ChannelCount::from(64)));
/// assert_eq!(AmbisonicOrder::new(8), None);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Unit)]
#[cfg_attr(feature = "serde", unit(Serde))]
#[unit(range(min = 0, max = 7))]
pub struct AmbisonicOrder(u8);

// The cap on the order is the cap on a bus: seventh order is exactly `MAX_CHANNELS`.
const _: () = assert!(AmbisonicOrder::MAX.channels().count() == MAX_CHANNELS);

impl AmbisonicOrder {
    /// Third order, the highest Furse-Malham defines ([`AmbisonicOrdering::FuMa`],
    /// [`AmbisonicNormalization::FuMa`]).
    pub const FUMA_MAX: Self = Self(3);

    /// The channels of a full-sphere signal of this order, `(order + 1)²`.
    #[must_use]
    pub const fn channels(self) -> ChannelCount {
        let n = self.0 as u16 + 1;
        ChannelCount::from_count(n * n)
    }

    /// The order whose full-sphere signal has `count` channels, the inverse of
    /// [`channels`](Self::channels): `Some` for 1, 4, 9, ..., 64 and `None` for any other count.
    ///
    /// ```
    /// use tutti_buffers::{AmbisonicOrder, ChannelCount};
    ///
    /// assert_eq!(AmbisonicOrder::from_channels(ChannelCount::QUAD), AmbisonicOrder::new(1));
    /// assert_eq!(AmbisonicOrder::from_channels(ChannelCount::from(5)), None);
    /// ```
    #[must_use]
    pub const fn from_channels(count: ChannelCount) -> Option<Self> {
        let mut order = 0;
        while order <= Self::MAX.0 {
            if Self(order).channels().count() == count.count() {
                return Some(Self(order));
            }
            order += 1;
        }
        None
    }
}

/// The order in which an ambisonic signal's channels are stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum AmbisonicOrdering {
    /// Ambisonic Channel Number order, used by AmbiX: channel `n = l² + l + m`, for degree `l`
    /// and order `m`. It is defined for every [`AmbisonicOrder`].
    Acn,
    /// Furse-Malham order (`W X Y Z ...`), defined only up to third order
    /// ([`AmbisonicOrder::FUMA_MAX`]): [`AmbisonicFormat::new`] refuses it above.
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
    /// Furse-Malham's scaling: [`MaxN`](Self::MaxN) with `W` at -3 dB, defined only up to third
    /// order ([`AmbisonicOrder::FUMA_MAX`]): [`AmbisonicFormat::new`] refuses it above.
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
///
/// Furse-Malham's ordering and scaling stop at third order, so a format that uses either above
/// it does not exist: [`new`](Self::new) and [`fuma`](Self::fuma) return `None` for one, and
/// deserializing one is an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct AmbisonicFormat {
    order: AmbisonicOrder,
    ordering: AmbisonicOrdering,
    normalization: AmbisonicNormalization,
}

impl AmbisonicFormat {
    /// A format of `order` stored in `ordering` and scaled by `normalization`, or `None` when
    /// either is Furse-Malham's and `order` is above third ([`AmbisonicOrder::FUMA_MAX`]), where
    /// Furse-Malham is not defined.
    ///
    /// ```
    /// use tutti_buffers::{AmbisonicFormat, AmbisonicNormalization, AmbisonicOrder, AmbisonicOrdering};
    ///
    /// let fifth = AmbisonicOrder::new(5).unwrap();
    /// assert!(AmbisonicFormat::new(fifth, AmbisonicOrdering::Acn, AmbisonicNormalization::N3d).is_some());
    /// assert!(AmbisonicFormat::new(fifth, AmbisonicOrdering::FuMa, AmbisonicNormalization::MaxN).is_none());
    /// assert!(AmbisonicFormat::new(fifth, AmbisonicOrdering::Acn, AmbisonicNormalization::FuMa).is_none());
    /// ```
    #[must_use]
    pub const fn new(
        order: AmbisonicOrder,
        ordering: AmbisonicOrdering,
        normalization: AmbisonicNormalization,
    ) -> Option<Self> {
        let fuma = matches!(ordering, AmbisonicOrdering::FuMa)
            || matches!(normalization, AmbisonicNormalization::FuMa);
        if fuma && order.0 > AmbisonicOrder::FUMA_MAX.0 {
            return None;
        }
        Some(Self {
            order,
            ordering,
            normalization,
        })
    }

    /// AmbiX: ACN order, SN3D scaling, defined at every order.
    #[must_use]
    pub const fn ambix(order: AmbisonicOrder) -> Self {
        Self {
            order,
            ordering: AmbisonicOrdering::Acn,
            normalization: AmbisonicNormalization::Sn3d,
        }
    }

    /// Furse-Malham B-format: FuMa order and scaling, or `None` above third order
    /// ([`AmbisonicOrder::FUMA_MAX`]).
    #[must_use]
    pub const fn fuma(order: AmbisonicOrder) -> Option<Self> {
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

/// Reads the three fields and refuses a Furse-Malham format above third order, as
/// [`AmbisonicFormat::new`] does.
#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for AmbisonicFormat {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(serde::Deserialize)]
        #[serde(rename = "AmbisonicFormat")]
        struct Fields {
            order: AmbisonicOrder,
            ordering: AmbisonicOrdering,
            normalization: AmbisonicNormalization,
        }
        let f = Fields::deserialize(deserializer)?;
        Self::new(f.order, f.ordering, f.normalization).ok_or_else(|| {
            serde::de::Error::custom(format_args!(
                "Furse-Malham is defined only up to third order, not order {}",
                f.order.get()
            ))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_order_range_is_zero_to_seventh() {
        crate::contract::check_range_contract(&crate::contract::RangeContract {
            new: AmbisonicOrder::new,
            get: AmbisonicOrder::get,
            valid: &[0, 1, 2, 3, 7],
            invalid: &[8, 255],
        });
    }

    /// An order `n` signal has `(n + 1)²` spherical harmonics: 1, 4, 9, 16, ..., 64.
    #[test]
    fn the_width_is_the_square_of_order_plus_one() {
        for (order, width) in [(0u8, 1u16), (1, 4), (2, 9), (3, 16), (4, 25), (7, 64)] {
            let f = AmbisonicFormat::ambix(AmbisonicOrder::new(order).unwrap());
            assert_eq!(f.channels().count(), usize::from(width));
        }
    }

    /// Every count a `ChannelCount` holds: the eight square counts `(n + 1)²` give order `n` back,
    /// and every other count, 81 and above included, has no order.
    #[test]
    fn a_count_has_an_order_only_when_it_is_a_square_of_order_plus_one() {
        let squares = [
            (1u16, 0u8),
            (4, 1),
            (9, 2),
            (16, 3),
            (25, 4),
            (36, 5),
            (49, 6),
            (64, 7),
        ];
        for count in 0..=u16::MAX {
            let expected = squares
                .iter()
                .find(|&&(c, _)| c == count)
                .map(|&(_, order)| AmbisonicOrder::new(order).unwrap());
            assert_eq!(
                AmbisonicOrder::from_channels(ChannelCount::from_count(count)),
                expected,
                "{count}"
            );
        }
    }

    #[test]
    fn the_two_named_formats_state_their_conventions() {
        let ambix = AmbisonicFormat::ambix(AmbisonicOrder::new(2).unwrap());
        assert_eq!(ambix.ordering(), AmbisonicOrdering::Acn);
        assert_eq!(ambix.normalization(), AmbisonicNormalization::Sn3d);
        let fuma = AmbisonicFormat::fuma(AmbisonicOrder::new(1).unwrap()).unwrap();
        assert_eq!(fuma.ordering(), AmbisonicOrdering::FuMa);
        assert_eq!(fuma.normalization(), AmbisonicNormalization::FuMa);
        assert_eq!(fuma.order(), AmbisonicOrder::new(1).unwrap());
    }

    /// Furse-Malham, in its ordering or its scaling, is a format up to third order and not
    /// above; ACN with any other scaling is one at every order.
    #[test]
    fn furse_malham_stops_at_third_order() {
        use AmbisonicNormalization::{FuMa as FumaScale, MaxN, N3d, Sn3d};
        use AmbisonicOrdering::{Acn, FuMa as FumaOrder};
        for order in 0..=7u8 {
            let o = AmbisonicOrder::new(order).unwrap();
            let defined = order <= 3;
            assert_eq!(
                AmbisonicFormat::new(o, FumaOrder, MaxN).is_some(),
                defined,
                "{order}"
            );
            assert_eq!(
                AmbisonicFormat::new(o, Acn, FumaScale).is_some(),
                defined,
                "{order}"
            );
            assert_eq!(AmbisonicFormat::fuma(o).is_some(), defined, "{order}");
            assert!(AmbisonicFormat::new(o, Acn, N3d).is_some(), "{order}");
            assert!(AmbisonicFormat::new(o, Acn, Sn3d).is_some(), "{order}");
        }
        assert_eq!(AmbisonicOrder::FUMA_MAX.get(), 3);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn a_format_serializes_with_its_order_as_a_bare_number_and_refuses_an_eighth() {
        let f = AmbisonicFormat::ambix(AmbisonicOrder::new(7).unwrap());
        crate::contract::check_round_trip(
            &f,
            r#"{"order":7,"ordering":"Acn","normalization":"Sn3d"}"#,
        );
        assert!(
            serde_json::from_str::<AmbisonicFormat>(
                r#"{"order":8,"ordering":"Acn","normalization":"Sn3d"}"#
            )
            .is_err()
        );
    }

    /// A Furse-Malham format above third order does not read back, by either field.
    #[cfg(feature = "serde")]
    #[test]
    fn a_furse_malham_format_above_third_order_does_not_deserialize() {
        let third = r#"{"order":3,"ordering":"FuMa","normalization":"FuMa"}"#;
        assert_eq!(
            serde_json::from_str::<AmbisonicFormat>(third).ok(),
            AmbisonicFormat::fuma(AmbisonicOrder::FUMA_MAX)
        );
        for json in [
            r#"{"order":4,"ordering":"FuMa","normalization":"FuMa"}"#,
            r#"{"order":4,"ordering":"FuMa","normalization":"N3d"}"#,
            r#"{"order":5,"ordering":"Acn","normalization":"FuMa"}"#,
        ] {
            let err = serde_json::from_str::<AmbisonicFormat>(json).unwrap_err();
            assert!(err.to_string().contains("third order"), "{json}: {err}");
        }
    }
}
