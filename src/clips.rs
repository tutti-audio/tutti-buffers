//! [`Clips`]: how many sample values a conversion held at the edge of an integer format's range.

use core::iter::Sum;
use core::ops::{Add, AddAssign};

/// A count of clipped sample values: a float or a wider integer whose rounded value fell outside
/// the integer target's range and was held at its `MIN` or `MAX` ([`Sample`](crate::Sample)).
///
/// A NaN reads as `0` and is not a clip; into a float format nothing clips. A bare number becomes
/// one with [`new`](Self::new) and leaves with [`get`](Self::get).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Clips(u64);

impl Clips {
    /// No value clipped.
    pub const ZERO: Self = Self(0);

    /// `count` clipped values.
    #[must_use]
    pub const fn new(count: u64) -> Self {
        Self(count)
    }

    /// The count.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

impl Add for Clips {
    type Output = Self;

    fn add(self, rhs: Self) -> Self {
        Self(self.0.saturating_add(rhs.0))
    }
}

impl AddAssign for Clips {
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs;
    }
}

impl Sum for Clips {
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Self::ZERO, Add::add)
    }
}

#[cfg(test)]
mod tests {
    use super::Clips;

    #[test]
    fn clips_add_and_saturate() {
        assert_eq!(Clips::new(2) + Clips::new(3), Clips::new(5));
        assert_eq!(Clips::new(u64::MAX) + Clips::new(1), Clips::new(u64::MAX));
        assert_eq!(
            [Clips::new(1), Clips::new(4)].into_iter().sum::<Clips>(),
            Clips::new(5)
        );
        assert_eq!(Clips::default(), Clips::ZERO);
    }
}
