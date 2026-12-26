//! [`AmbisonicFormat`], a way to record sound from all directions, as opposed to speaker feeds.

use crate::{ChannelCount, MAX_CHANNELS};
use tutti_units::Unit;

/// How finely an ambisonic signal records direction, from 0 to 7.
///
/// *Ambisonics* stores a sound field, not speaker signals. A higher order places sounds more
/// exactly and needs more channels: `(order + 1)²` of them.
///
/// # Examples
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
    /// Third order, the highest that the Furse-Malham convention defines.
    pub const FUMA_MAX: Self = Self(3);

    /// Returns the number of channels of a full-sphere signal, `(order + 1)²`.
    ///
    /// # Examples
    ///
    /// Third order has sixteen:
    ///
    /// ```
    /// use tutti_buffers::{AmbisonicOrder, ChannelCount};
    ///
    /// let third = AmbisonicOrder::new(3).unwrap();
    /// assert_eq!(third.channels(), ChannelCount::from(16));
    /// ```
    #[must_use]
    pub const fn channels(self) -> ChannelCount {
        let n = self.0 as u16 + 1;
        ChannelCount::from_count(n * n)
    }

    /// Returns the order that has `count` channels, or `None` if no order does.
    ///
    /// # Examples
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

/// The order in which the channels of an ambisonic signal are stored.
///
/// # Examples
///
/// ```
/// use tutti_buffers::{AmbisonicFormat, AmbisonicOrder, AmbisonicOrdering};
///
/// let format = AmbisonicFormat::ambix(AmbisonicOrder::new(1).unwrap());
/// assert_eq!(format.ordering(), AmbisonicOrdering::Acn);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum AmbisonicOrdering {
    /// Ambisonic Channel Number order, used by the AmbiX format.
    ///
    /// Channel `n = l² + l + m` holds the component of degree `l` and index `m`. It is defined at
    /// every order.
    Acn,
    /// Furse-Malham order (`W X Y Z ...`), defined only up to third order.
    FuMa,
}

/// How the channels of an ambisonic signal are scaled.
///
/// # Examples
///
/// ```
/// use tutti_buffers::{AmbisonicFormat, AmbisonicNormalization, AmbisonicOrder};
///
/// let format = AmbisonicFormat::ambix(AmbisonicOrder::new(1).unwrap());
/// assert_eq!(format.normalization(), AmbisonicNormalization::Sn3d);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum AmbisonicNormalization {
    /// Schmidt semi-normalised, as AmbiX uses.
    Sn3d,
    /// Fully normalised.
    N3d,
    /// Each channel's peak value is one.
    MaxN,
    /// Furse-Malham's scaling: [`MaxN`](Self::MaxN) with `W` at -3 dB, defined only up to third
    /// order.
    FuMa,
    /// [`Sn3d`](Self::Sn3d) over the horizontal plane only.
    Sn2d,
    /// [`N3d`](Self::N3d) over the horizontal plane only.
    N2d,
}

/// The components of Furse-Malham's channels, `W X Y Z R S T U V K L M N O P Q`, as degree and
/// index.
const FUMA_COMPONENTS: [(u8, i8); 16] = [
    (0, 0),
    (1, 1),
    (1, -1),
    (1, 0),
    (2, 0),
    (2, 1),
    (2, -1),
    (2, 2),
    (2, -2),
    (3, 0),
    (3, 1),
    (3, -1),
    (3, 2),
    (3, -2),
    (3, 3),
    (3, -3),
];

/// What one channel of an ambisonic signal holds: one spherical harmonic.
///
/// A *spherical harmonic* is one pattern of directions. [`AmbisonicFormat::components`] lists those
/// of a format.
///
/// # Examples
///
/// ```
/// use tutti_buffers::{AmbisonicFormat, AmbisonicOrder};
///
/// let format = AmbisonicFormat::ambix(AmbisonicOrder::new(1).unwrap());
/// let first = format.components().next().unwrap();
/// assert_eq!((first.degree().get(), first.index(), first.acn()), (0, 0, 0));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AmbisonicComponent {
    degree: AmbisonicOrder,
    /// From `-degree` to `degree`.
    index: i8,
}

impl AmbisonicComponent {
    /// Returns the degree `l`: the lowest order that has this component.
    ///
    /// See [`AmbisonicComponent`](Self#examples) for an example.
    #[must_use]
    pub const fn degree(self) -> AmbisonicOrder {
        self.degree
    }

    /// Returns the index `m`, from `-l` to `l`.
    ///
    /// The components with `m = l` and `m = -l` are the horizontal ones.
    ///
    /// See [`AmbisonicComponent`](Self#examples) for an example.
    #[must_use]
    pub const fn index(self) -> i8 {
        self.index
    }

    /// Returns the Ambisonic Channel Number, `l² + l + m`.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{AmbisonicFormat, AmbisonicOrder};
    ///
    /// // Degree 1, index 1 is channel 1² + 1 + 1.
    /// let format = AmbisonicFormat::ambix(AmbisonicOrder::new(1).unwrap());
    /// let last = format.components().last().unwrap();
    /// assert_eq!((last.degree().get(), last.index(), last.acn()), (1, 1, 3));
    /// ```
    #[must_use]
    pub const fn acn(self) -> u8 {
        let degree = self.degree.0;
        (degree * degree + degree).strict_add_signed(self.index)
    }
}

/// An ambisonic signal's layout: its order, the order of its channels and their scaling.
///
/// Most current files use *AmbiX*; older ones use *Furse-Malham* (FuMa).
///
/// # Examples
///
/// First-order AmbiX has four channels:
///
/// ```
/// use tutti_buffers::{AmbisonicFormat, AmbisonicOrder, ChannelCount};
///
/// let first = AmbisonicFormat::ambix(AmbisonicOrder::new(1).unwrap());
/// assert_eq!(first.channels(), ChannelCount::QUAD);
/// ```
///
/// # Channel counts
///
/// The count is `(order + 1)²`, except for a *mixed-order* format, which records height less
/// finely. Only [`fuma_mixed`](Self::fuma_mixed) creates one. So ask [`channels`](Self::channels),
/// not the order.
///
/// # Limits
///
/// Furse-Malham stops at third order. A format that uses its ordering or scaling above that does
/// not exist: [`new`](Self::new) returns `None`, and loading one with `serde` is an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AmbisonicFormat {
    order: AmbisonicOrder,
    /// At most `order`, and equal to it unless both the ordering and the scaling are FuMa's.
    vertical_order: AmbisonicOrder,
    ordering: AmbisonicOrdering,
    normalization: AmbisonicNormalization,
}

impl AmbisonicFormat {
    /// Creates a format from an order, a channel ordering and a scaling.
    ///
    /// Returns `None` if the ordering or the scaling is Furse-Malham's and the order is above
    /// third.
    ///
    /// # Examples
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
            vertical_order: order,
            ordering,
            normalization,
        })
    }

    /// Creates an AmbiX format: ACN ordering and SN3D scaling.
    ///
    /// See [`AmbisonicFormat`](Self#examples) for an example.
    #[must_use]
    pub const fn ambix(order: AmbisonicOrder) -> Self {
        Self {
            order,
            vertical_order: order,
            ordering: AmbisonicOrdering::Acn,
            normalization: AmbisonicNormalization::Sn3d,
        }
    }

    /// Creates a Furse-Malham format, or returns `None` above third order.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{AmbisonicFormat, AmbisonicOrder};
    ///
    /// assert!(AmbisonicFormat::fuma(AmbisonicOrder::new(3).unwrap()).is_some());
    /// assert!(AmbisonicFormat::fuma(AmbisonicOrder::new(4).unwrap()).is_none());
    /// ```
    #[must_use]
    pub const fn fuma(order: AmbisonicOrder) -> Option<Self> {
        Self::new(order, AmbisonicOrdering::FuMa, AmbisonicNormalization::FuMa)
    }

    /// Creates a mixed-order Furse-Malham format, as `.amb` files store.
    ///
    /// It has every component up to `vertical_order`. Above that it has only the two horizontal
    /// ones of each order, in FuMa order. A `vertical_order` of 0 is horizontal only.
    ///
    /// Returns `None` if `order` is above third or `vertical_order` is above `order`. Equal orders
    /// give the same as [`fuma`](Self::fuma).
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{AmbisonicFormat, AmbisonicOrder, ChannelCount};
    ///
    /// let [zero, first, second] = [0, 1, 2].map(|order| AmbisonicOrder::new(order).unwrap());
    /// // W, X, Y, U and V.
    /// let horizontal = AmbisonicFormat::fuma_mixed(second, zero).unwrap();
    /// assert_eq!(horizontal.channels(), ChannelCount::from(5));
    /// // W, X, Y, Z, U and V.
    /// let mixed = AmbisonicFormat::fuma_mixed(second, first).unwrap();
    /// assert_eq!(mixed.channels(), ChannelCount::from(6));
    /// assert_eq!(AmbisonicFormat::fuma_mixed(first, second), None);
    /// ```
    #[must_use]
    pub const fn fuma_mixed(order: AmbisonicOrder, vertical_order: AmbisonicOrder) -> Option<Self> {
        if order.0 > AmbisonicOrder::FUMA_MAX.0 || vertical_order.0 > order.0 {
            return None;
        }
        Some(Self {
            order,
            vertical_order,
            ordering: AmbisonicOrdering::FuMa,
            normalization: AmbisonicNormalization::FuMa,
        })
    }

    /// Returns the order. For a mixed-order format this is the horizontal order.
    #[must_use]
    pub const fn order(&self) -> AmbisonicOrder {
        self.order
    }

    /// Returns the order up to which height is recorded.
    ///
    /// It is less than [`order`](Self::order) only for a mixed-order format.
    #[must_use]
    pub const fn vertical_order(&self) -> AmbisonicOrder {
        self.vertical_order
    }

    /// Returns the channel ordering.
    #[must_use]
    pub const fn ordering(&self) -> AmbisonicOrdering {
        self.ordering
    }

    /// Returns the scaling.
    #[must_use]
    pub const fn normalization(&self) -> AmbisonicNormalization {
        self.normalization
    }

    /// Returns the number of channels.
    ///
    /// It is `(vertical_order + 1)²`, plus two for each order above the vertical one.
    #[must_use]
    pub const fn channels(&self) -> ChannelCount {
        let horizontal_only = (self.order.0 - self.vertical_order.0) as u16;
        let full_sphere = self.vertical_order.channels().count() as u16;
        ChannelCount::from_count(full_sphere + 2 * horizontal_only)
    }

    /// Returns what each channel holds, starting with channel 0.
    ///
    /// # Examples
    ///
    /// The two conventions store the same first-order components in different orders:
    ///
    /// ```
    /// use tutti_buffers::{AmbisonicFormat, AmbisonicOrder};
    ///
    /// let first = AmbisonicOrder::new(1).unwrap();
    /// let numbers = |format: AmbisonicFormat| {
    ///     format.components().map(|component| component.acn()).collect::<Vec<_>>()
    /// };
    /// // W, Y, Z and X.
    /// assert_eq!(numbers(AmbisonicFormat::ambix(first)), [0, 1, 2, 3]);
    /// // W, X, Y and Z.
    /// assert_eq!(numbers(AmbisonicFormat::fuma(first).unwrap()), [0, 3, 1, 2]);
    /// ```
    pub fn components(&self) -> impl ExactSizeIterator<Item = AmbisonicComponent> + Clone + use<> {
        let format = *self;
        (0..self.channels().count()).map(move |channel| format.component(channel))
    }

    /// The component of `channel`, which must be less than the channel count.
    fn component(&self, channel: usize) -> AmbisonicComponent {
        let (degree, index) = match self.ordering {
            AmbisonicOrdering::Acn => {
                let degree = channel.isqrt();
                let index = channel as i8 - (degree * degree + degree) as i8;
                (degree as u8, index)
            }
            AmbisonicOrdering::FuMa => FUMA_COMPONENTS
                .into_iter()
                .filter(|&(degree, index)| {
                    degree <= self.vertical_order.0 || index.unsigned_abs() == degree
                })
                .nth(channel)
                .expect("a Furse-Malham format has at most 16 channels"),
        };
        AmbisonicComponent {
            degree: AmbisonicOrder(degree),
            index,
        }
    }
}

#[cfg(feature = "serde")]
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(rename = "AmbisonicFormat")]
struct Fields {
    order: AmbisonicOrder,
    ordering: AmbisonicOrdering,
    normalization: AmbisonicNormalization,
    /// Absent in data written before mixed-order formats existed, which has every component. A
    /// format that does not store the names of fields, such as postcard, cannot read such data.
    #[serde(default)]
    vertical_order: Option<AmbisonicOrder>,
}

#[cfg(feature = "serde")]
impl serde::Serialize for AmbisonicFormat {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        Fields {
            order: self.order,
            ordering: self.ordering,
            normalization: self.normalization,
            vertical_order: Some(self.vertical_order),
        }
        .serialize(serializer)
    }
}

/// Reads the fields and refuses what no constructor creates: a Furse-Malham format above third
/// order, and a vertical order that is above the order or that differs from it in a format other
/// than Furse-Malham's.
#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for AmbisonicFormat {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let f = Fields::deserialize(deserializer)?;
        let format = Self::new(f.order, f.ordering, f.normalization).ok_or_else(|| {
            serde::de::Error::custom(format_args!(
                "Furse-Malham is defined only up to third order, not order {}",
                f.order.get()
            ))
        })?;
        match f.vertical_order {
            Some(vertical_order) if vertical_order != f.order => {
                Self::fuma_mixed(f.order, vertical_order)
                    .filter(|mixed| Some(format) == Self::fuma(mixed.order))
                    .ok_or_else(|| {
                        serde::de::Error::custom(format_args!(
                            "no such format has order {} and vertical order {}",
                            f.order.get(),
                            vertical_order.get()
                        ))
                    })
            }
            _ => Ok(format),
        }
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
            r#"{"order":7,"ordering":"Acn","normalization":"Sn3d","vertical_order":7}"#,
        );
        let [first, second] = [1, 2].map(|order| AmbisonicOrder::new(order).unwrap());
        crate::contract::check_round_trip(
            &AmbisonicFormat::fuma_mixed(second, first).unwrap(),
            r#"{"order":2,"ordering":"FuMa","normalization":"FuMa","vertical_order":1}"#,
        );
        assert!(
            serde_json::from_str::<AmbisonicFormat>(
                r#"{"order":8,"ordering":"Acn","normalization":"Sn3d"}"#
            )
            .is_err()
        );
    }

    /// The table of "The AMB Ambisonic File Format" by Richard Dobson
    /// (<https://web.archive.org/web/20130522012313/http://people.bath.ac.uk/masrwd/bformat.html>):
    /// `W X Y` is 3, `W X Y U V` 5, and so on.
    #[test]
    fn mixed_orders_have_the_channel_counts_of_the_amb_format() {
        let order = |order| AmbisonicOrder::new(order).unwrap();
        for (horizontal, vertical, count) in [
            (1u8, 0u8, 3u16),
            (1, 1, 4),
            (2, 0, 5),
            (2, 1, 6),
            (2, 2, 9),
            (3, 0, 7),
            (3, 1, 8),
            (3, 2, 11),
            (3, 3, 16),
        ] {
            let format = AmbisonicFormat::fuma_mixed(order(horizontal), order(vertical)).unwrap();
            assert_eq!(format.channels(), ChannelCount::from(count));
            assert_eq!(format.order(), order(horizontal));
            assert_eq!(format.vertical_order(), order(vertical));
            assert_eq!(format.ordering(), AmbisonicOrdering::FuMa);
            assert_eq!(format.normalization(), AmbisonicNormalization::FuMa);
            let is_full = horizontal == vertical;
            assert_eq!(
                Some(format) == AmbisonicFormat::fuma(order(horizontal)),
                is_full
            );
        }
        assert_eq!(AmbisonicFormat::fuma_mixed(order(1), order(2)), None);
        assert_eq!(AmbisonicFormat::fuma_mixed(order(4), order(0)), None);
        assert_eq!(
            AmbisonicFormat::fuma_mixed(order(0), order(0)),
            AmbisonicFormat::fuma(order(0))
        );
        let ambix = AmbisonicFormat::ambix(order(3));
        assert_eq!(ambix.vertical_order(), order(3));
    }

    /// The harmonic of each letter is in the table of
    /// <https://en.wikipedia.org/wiki/Ambisonic_data_exchange_formats>. An `.amb` file leaves out
    /// the letters of absent components
    /// (<https://web.archive.org/web/20130522012313/http://people.bath.ac.uk/masrwd/bformat.html>).
    #[test]
    fn furse_malham_components_have_the_order_of_the_amb_format() {
        let named = |name| match name {
            'W' => (0, 0),
            'X' => (1, 1),
            'Y' => (1, -1),
            'Z' => (1, 0),
            'R' => (2, 0),
            'S' => (2, 1),
            'T' => (2, -1),
            'U' => (2, 2),
            'V' => (2, -2),
            'K' => (3, 0),
            'L' => (3, 1),
            'M' => (3, -1),
            'N' => (3, 2),
            'O' => (3, -2),
            'P' => (3, 3),
            'Q' => (3, -3),
            _ => unreachable!(),
        };
        let order = |order| AmbisonicOrder::new(order).unwrap();
        for (horizontal, vertical, names) in [
            (0u8, 0u8, "W"),
            (1, 0, "WXY"),
            (1, 1, "WXYZ"),
            (2, 0, "WXYUV"),
            (2, 1, "WXYZUV"),
            (2, 2, "WXYZRSTUV"),
            (3, 0, "WXYUVPQ"),
            (3, 1, "WXYZUVPQ"),
            (3, 2, "WXYZRSTUVPQ"),
            (3, 3, "WXYZRSTUVKLMNOPQ"),
        ] {
            let format = AmbisonicFormat::fuma_mixed(order(horizontal), order(vertical)).unwrap();
            let components = format.components();
            assert_eq!(components.len(), format.channels().count(), "{names}");
            assert!(
                components
                    .map(|component| (component.degree().get(), component.index()))
                    .eq(names.chars().map(named)),
                "{names}"
            );
        }
    }

    /// The channels in ACN order are the harmonics by degree, and by index within a degree.
    #[test]
    fn acn_components_are_sorted_by_degree_and_index() {
        for order in 0..=7u8 {
            let format = AmbisonicFormat::ambix(AmbisonicOrder::new(order).unwrap());
            let components = format.components();
            assert_eq!(components.len(), format.channels().count());
            let expected = (0..=order as i8).flat_map(|l| (-l..=l).map(move |m| (l as u8, m)));
            assert!(
                components
                    .clone()
                    .map(|component| (component.degree().get(), component.index()))
                    .eq(expected)
            );
            assert!(
                components
                    .map(AmbisonicComponent::acn)
                    .eq(0..(order + 1).pow(2))
            );
        }
    }

    /// Data without a vertical order has every component. A vertical order that no constructor
    /// creates is refused.
    #[cfg(feature = "serde")]
    #[test]
    fn the_vertical_order_is_optional_and_checked() {
        let old = r#"{"order":2,"ordering":"FuMa","normalization":"FuMa"}"#;
        assert_eq!(
            serde_json::from_str::<AmbisonicFormat>(old).ok(),
            AmbisonicFormat::fuma(AmbisonicOrder::new(2).unwrap())
        );
        for json in [
            r#"{"order":1,"ordering":"FuMa","normalization":"FuMa","vertical_order":2}"#,
            r#"{"order":2,"ordering":"Acn","normalization":"Sn3d","vertical_order":1}"#,
            r#"{"order":2,"ordering":"FuMa","normalization":"MaxN","vertical_order":1}"#,
        ] {
            let error = serde_json::from_str::<AmbisonicFormat>(json).unwrap_err();
            assert!(
                error.to_string().contains("vertical order"),
                "{json}: {error}"
            );
        }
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
