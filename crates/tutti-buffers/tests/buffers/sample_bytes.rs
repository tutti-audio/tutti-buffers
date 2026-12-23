//! A `Sample`'s stored bytes, through the trait: the figures are the formats' own layouts.

use tutti_buffers::{I24, Sample};

/// `value` has the bytes `be` most significant first and their reverse least significant first,
/// and both read back as `value`.
#[track_caller]
fn check<S: Sample>(value: S, be: &[u8]) {
    let le: Vec<u8> = be.iter().rev().copied().collect();
    assert_eq!(value.to_be_bytes().as_ref(), be);
    assert_eq!(value.to_le_bytes().as_ref(), le);
    assert_eq!(be.len() * 8, S::BITS as usize);
    assert_eq!(S::from_be_bytes(S::Bytes::try_from(be).unwrap()), value);
    assert_eq!(S::from_le_bytes(S::Bytes::try_from(&le).unwrap()), value);
}

#[test]
fn signed_integers_are_twos_complement() {
    check(-2i8, &[0xfe]);
    check(0x0102i16, &[0x01, 0x02]);
    check(I24::new(-2).unwrap(), &[0xff, 0xff, 0xfe]);
    check(I24::MIN, &[0x80, 0x00, 0x00]);
    check(0x0102_0304i32, &[0x01, 0x02, 0x03, 0x04]);
}

/// The bytes are the stored value's, so silence is mid-scale and not zero.
#[test]
fn offset_binary_keeps_its_offset() {
    check(u8::SILENCE, &[0x80]);
    check(u16::SILENCE, &[0x80, 0x00]);
    check(u32::SILENCE, &[0x80, 0x00, 0x00, 0x00]);
}

/// IEEE 754: 1.0 is `0x3F80_0000` in single and `0x3FF0_0000_0000_0000` in double precision.
#[test]
fn floats_are_their_ieee_754_bits() {
    check(1.0f32, &[0x3f, 0x80, 0x00, 0x00]);
    check(-1.0f64, &[0xbf, 0xf0, 0, 0, 0, 0, 0, 0]);
}

/// A NaN's payload is part of the stored value.
#[test]
fn a_nan_keeps_its_payload() {
    let bits = 0x7fc0_1234u32;
    let read = <f32 as Sample>::from_be_bytes(bits.to_be_bytes());
    assert_eq!(Sample::to_be_bytes(read), bits.to_be_bytes());
}

#[test]
fn a_slice_of_another_length_is_not_a_value() {
    assert!(<I24 as Sample>::Bytes::try_from(&[0u8; 4][..]).is_err());
}
