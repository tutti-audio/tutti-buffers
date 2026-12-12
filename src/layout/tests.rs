use super::*;

/// Frames <-> interleaved length, checked at six channels, where confusing
/// the two is a 6x error rather than a 2x one that can hide in a round
/// number.
#[test]
fn interleaved_len_is_frames_times_width() {
    let six = ChannelLayout::from(6u16);
    assert_eq!(six.interleaved_len(Samples::new(10)), 60);
    assert_eq!(six.from_interleaved_len(60), Samples::new(10));
    assert_eq!(ChannelLayout::STEREO.interleaved_len(Samples::new(3)), 6);

    // A trailing partial frame is not a frame.
    assert_eq!(six.from_interleaved_len(65), Samples::new(10));
    assert_eq!(
        ChannelLayout::STEREO.from_interleaved_len(7),
        Samples::new(3)
    );
    // Round trip from the frame side is exact.
    for n in [0usize, 1, 7, 512] {
        let f = Samples::new(n);
        assert_eq!(six.from_interleaved_len(six.interleaved_len(f)), f);
    }
}

/// A zero-width buffer holds no frames, and says so rather than dividing
/// by zero.
#[test]
fn an_empty_layout_holds_no_frames() {
    assert_eq!(ChannelLayout::EMPTY.from_interleaved_len(64), Samples::ZERO);
    assert_eq!(ChannelLayout::EMPTY.interleaved_len(Samples::new(64)), 0);
}

/// Every count has exactly one representation, so equal counts are always
/// equal values — including for the widths that have names, and whichever
/// of the two constructors built them.
#[test]
fn construction_is_canonical() {
    assert_eq!(ChannelLayout::from(1u16), ChannelLayout::MONO);
    assert_eq!(ChannelLayout::from(2u16), ChannelLayout::STEREO);
    assert_eq!(ChannelLayout::from(4u16), ChannelLayout::QUAD);
    assert_eq!(ChannelLayout::from(0u16), ChannelLayout::EMPTY);
    assert_eq!(ChannelLayout::from(6u16).count(), 6);

    // The `const` primitive and the `From` impls must not diverge — the
    // latter delegate to the former, and call sites mix both.
    for n in 0..=12u16 {
        assert_eq!(ChannelLayout::from_count(n), ChannelLayout::from(n));
    }
}

/// The lossless widths convert infallibly and the wide ones through
/// `TryFrom`, to the same value.
#[test]
fn every_integer_width_converts() {
    assert_eq!(ChannelLayout::from(2u8), ChannelLayout::STEREO);
    assert_eq!(ChannelLayout::from(2u16), ChannelLayout::STEREO);
    assert_eq!(ChannelLayout::try_from(2u32), Ok(ChannelLayout::STEREO));
    assert_eq!(ChannelLayout::try_from(2usize), Ok(ChannelLayout::STEREO));
    assert_eq!(
        ChannelLayout::try_from(usize::from(u16::MAX)).map(ChannelLayout::count),
        Ok(usize::from(u16::MAX))
    );
    for n in 0..=u8::MAX {
        assert_eq!(ChannelLayout::from(n).count(), usize::from(n));
    }
    let inferred: ChannelLayout = 6u16.into();
    assert_eq!(inferred.count(), 6);
}

/// A count past `u16::MAX` is an error carrying the refused count, never a
/// narrower layout.
#[test]
fn a_count_beyond_u16_is_refused_not_truncated() {
    for raw in [65_536usize, 65_537, 65_538, 70_000] {
        assert_eq!(
            ChannelLayout::try_from(raw),
            Err(TryFromChannelLayoutError::TooWide(raw as u64))
        );
    }
    assert_eq!(
        ChannelLayout::try_from(usize::from(u16::MAX)),
        Ok(ChannelLayout::from(u16::MAX))
    );
    assert_eq!(
        ChannelLayout::try_from(70_000u32),
        Err(TryFromChannelLayoutError::TooWide(70_000))
    );
    assert_eq!(
        ChannelLayout::try_from(u32::MAX),
        Err(TryFromChannelLayoutError::TooWide(u64::from(u32::MAX)))
    );
    assert!(
        TryFromChannelLayoutError::TooWide(65_536)
            .to_string()
            .contains("65536 channels")
    );
}

/// `clamped` saturates at `u16::MAX` instead of wrapping.
#[test]
fn clamped_saturates() {
    assert_eq!(ChannelLayout::clamped(2), ChannelLayout::STEREO);
    assert_eq!(
        ChannelLayout::clamped(65_535).count(),
        usize::from(u16::MAX)
    );
    assert_eq!(
        ChannelLayout::clamped(65_536).count(),
        usize::from(u16::MAX)
    );
    assert_eq!(
        ChannelLayout::clamped(65_538).count(),
        usize::from(u16::MAX)
    );
    assert_eq!(
        ChannelLayout::clamped(usize::MAX).count(),
        usize::from(u16::MAX)
    );
}

/// The named constants report the widths their names claim.
#[test]
fn the_named_widths_have_the_counts_they_say() {
    assert_eq!(ChannelLayout::EMPTY.count(), 0);
    assert_eq!(ChannelLayout::MONO.count(), 1);
    assert_eq!(ChannelLayout::STEREO.count(), 2);
    assert_eq!(ChannelLayout::QUAD.count(), 4);
}

#[test]
fn is_mono_is_true_for_exactly_one_channel() {
    assert!(ChannelLayout::MONO.is_mono());
    assert!(!ChannelLayout::STEREO.is_mono());
    assert!(!ChannelLayout::QUAD.is_mono());
    assert!(!ChannelLayout::from_count(6).is_mono());
}

/// An empty layout has no second channel to read, and no first one either:
/// both predicates must reject it.
#[test]
fn an_empty_layout_is_neither_mono_nor_multi() {
    let empty = ChannelLayout::EMPTY;
    assert_eq!(empty.count(), 0);
    assert!(!empty.is_multi(), "the empty layout has no second channel");
    assert!(!empty.is_mono(), "the empty layout has no channels at all");
}

/// For every non-empty width the two predicates partition exactly.
#[test]
fn the_predicates_partition_every_non_empty_width() {
    for n in 1..=12u16 {
        let layout = ChannelLayout::from_count(n);
        assert_ne!(
            layout.is_mono(),
            layout.is_multi(),
            "width {n} must be exactly one of mono/multi"
        );
    }
}

/// `Debug` names the common widths.
///
/// Load-bearing, not cosmetic: width-mismatch errors (`PumpLoop::new`)
/// `Debug`-format both layouts, and a derived newtype `Debug` would print
/// `ChannelLayout(2)`.
#[test]
fn debug_names_the_common_widths() {
    assert_eq!(format!("{:?}", ChannelLayout::EMPTY), "Empty");
    assert_eq!(format!("{:?}", ChannelLayout::MONO), "Mono");
    assert_eq!(format!("{:?}", ChannelLayout::STEREO), "Stereo");
    assert_eq!(format!("{:?}", ChannelLayout::QUAD), "Quad");
    assert_eq!(format!("{:?}", ChannelLayout::from_count(6)), "6 channels");
}

/// Ordering is by width.
#[test]
fn ordering_is_by_channel_count() {
    assert!(ChannelLayout::MONO < ChannelLayout::STEREO);
    assert!(ChannelLayout::STEREO < ChannelLayout::QUAD);
    assert!(ChannelLayout::QUAD < ChannelLayout::from_count(6));
    assert!(ChannelLayout::EMPTY < ChannelLayout::MONO);

    let mut widths = [
        ChannelLayout::from_count(6),
        ChannelLayout::MONO,
        ChannelLayout::QUAD,
        ChannelLayout::STEREO,
    ];
    widths.sort();
    assert_eq!(
        widths.map(ChannelLayout::count),
        [1, 2, 4, 6],
        "sorting layouts must order them by width"
    );
}

/// A channel index is below `u16::MAX`, past the widest layout's last channel: `new`,
/// `TryFrom` and `of` agree.
#[test]
fn a_channel_index_is_below_the_widest_layouts_count() {
    crate::contract::check_range_contract(&crate::contract::RangeContract {
        new: ChannelIndex::new,
        get: ChannelIndex::get,
        valid: &[0, 1, MAX_CHANNELS, usize::from(u16::MAX) - 1],
        invalid: &[usize::from(u16::MAX), usize::MAX],
    });
}

/// A layout names the channels below its count and refuses the rest, including a channel
/// the static range admits; a layout wider than a bus names all its channels.
#[test]
fn a_layout_indexes_only_the_channels_it_has() {
    let stereo = ChannelLayout::STEREO;
    assert_eq!(stereo.index(1).map(ChannelIndex::get), Some(1));
    assert_eq!(stereo.index(2), None);
    assert_eq!(stereo.index(usize::MAX), None);
    assert_eq!(ChannelLayout::EMPTY.index(0), None);
    let wide = ChannelLayout::from_count(24);
    assert_eq!(wide.index(23).map(ChannelIndex::get), Some(23));
    assert_eq!(wide.index(24), None);
}
