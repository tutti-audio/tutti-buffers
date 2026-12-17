use super::*;

fn f(n: usize) -> FrameIndex {
    FrameIndex::new(n)
}

#[test]
fn a_series_reads_its_frames_by_typed_index() {
    let data = [10, 20, 30];
    let series = Series::new(&data);
    assert_eq!(series.len(), FrameCount::new(3));
    assert_eq!(series[f(1)], 20);
    assert_eq!(series.get(f(2)), Some(&30));
    assert_eq!(series.get(f(3)), None);
    assert!(!series.is_empty());
    assert!(Series::<u8>::new(&[]).is_empty());
    assert_eq!(Series::<u8>::new(&[]).get(f(0)), None);
}

#[test]
#[should_panic(expected = "index out of bounds")]
fn indexing_past_the_last_frame_panics() {
    let data = [1];
    let _ = Series::new(&data)[f(1)];
}

#[test]
fn iteration_and_the_slice_keep_time_order() {
    let data = [5, 6, 7];
    let series = Series::new(&data);
    assert_eq!(series.as_slice(), &[5, 6, 7]);
    assert_eq!(series.iter().copied().collect::<Vec<_>>(), [5, 6, 7]);
    let pairs: Vec<_> = series
        .len()
        .indices()
        .zip(series)
        .map(|(frame, &v)| (frame.get(), v))
        .collect();
    assert_eq!(pairs, [(0, 5), (1, 6), (2, 7)]);
}

#[test]
fn a_copy_of_a_series_views_the_same_data() {
    let data = [1, 2];
    let a = Series::new(&data);
    let b = a;
    assert_eq!(a, b);
    assert!(core::ptr::eq(a.as_slice(), b.as_slice()));
}

#[test]
fn a_mut_series_writes_through_to_its_slice() {
    let mut data = [0, 0, 0, 0];
    let mut series = SeriesMut::new(&mut data);
    assert_eq!(series.len(), FrameCount::new(4));
    series[f(0)] = 1;
    *series.get_mut(f(1)).unwrap() = 2;
    assert!(series.get_mut(f(4)).is_none());
    series.as_mut_slice()[2] = 3;
    for v in &mut series {
        *v += 10;
    }
    *series.iter_mut().last().unwrap() = 0;
    assert_eq!(series.as_series().as_slice(), &[11, 12, 13, 0]);
    assert_eq!(data, [11, 12, 13, 0]);
}

#[test]
fn a_reborrowed_mut_series_leaves_the_original_usable() {
    let mut data = [0, 0];
    let mut series = SeriesMut::new(&mut data);
    series.reborrow()[f(0)] = 5;
    series[f(1)] = 6;
    assert_eq!(series.as_series().as_slice(), &[5, 6]);
    assert!(!series.is_empty());
}
