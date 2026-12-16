//! Test checks that a value keeps its contract: a range-checked type's constructor, accessor and
//! conversions agree, and a wire type's JSON spelling is pinned in both directions.

use core::fmt::Debug;

/// What a type's author states: how to build it and which raws it takes.
#[derive(Debug)]
pub(crate) struct RangeContract<'a, T, R> {
    /// The checked constructor.
    pub(crate) new: fn(R) -> Option<T>,
    /// The accessor back to the raw.
    pub(crate) get: fn(T) -> R,
    /// Raws the type accepts.
    pub(crate) valid: &'a [R],
    /// Raws the type refuses.
    pub(crate) invalid: &'a [R],
}

/// Checks that a type keeps the range contract.
///
/// For each valid raw, `new`, `get`, `TryFrom` and `Into` agree. For each invalid raw, `new` is
/// `None` and `TryFrom` errs with an error that carries the raw (its `Debug` shows it).
///
/// # Panics
///
/// Panics, naming the raw, when the type breaks the contract.
pub(crate) fn check_range_contract<T, R>(c: &RangeContract<'_, T, R>)
where
    T: TryFrom<R> + Into<R> + Copy + PartialEq + Debug,
    R: Copy + Debug + PartialEq,
    <T as TryFrom<R>>::Error: Debug,
{
    assert!(
        !c.valid.is_empty() && !c.invalid.is_empty(),
        "state both sides of the range"
    );
    for &r in c.valid {
        let t = (c.new)(r).unwrap_or_else(|| panic!("new refused valid {r:?}"));
        assert_eq!((c.get)(t), r, "get(new({r:?}))");
        assert_eq!(T::try_from(r).ok(), Some(t), "try_from({r:?})");
        assert_eq!(Into::<R>::into(t), r, "into({r:?})");
    }
    for &r in c.invalid {
        assert!((c.new)(r).is_none(), "new accepted {r:?}");
        let err = T::try_from(r).expect_err(&format!("try_from accepted {r:?}"));
        assert!(
            format!("{err:?}").contains(&format!("{r:?}")),
            "the error for {r:?} does not carry it: {err:?}"
        );
    }
}

/// Checks that `value` serialises to exactly `json` and deserialises back to itself.
///
/// # Panics
///
/// Panics when `value` does not serialise to exactly `json`, or when `json` does not deserialise
/// back to `value`.
#[cfg(feature = "serde")]
pub(crate) fn check_round_trip<T>(value: &T, json: &str)
where
    T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + Debug,
{
    assert_eq!(
        serde_json::to_string(value).unwrap(),
        json,
        "{value:?} serialises to a different document"
    );
    assert_eq!(
        &serde_json::from_str::<T>(json).unwrap(),
        value,
        "{json} deserialises to a different value"
    );
}
