//! Tests for the byte conversions of `Sample`.

use tutti_buffers::{I24, Sample};

/// Checks the conversions between `sample` and its big-endian and little-endian bytes.
#[track_caller]
fn check_bytes<S: Sample>(sample: S, big_endian: &[u8]) {
    let little_endian: Vec<u8> = big_endian.iter().rev().copied().collect();
    assert_eq!(sample.to_be_bytes().as_ref(), big_endian);
    assert_eq!(sample.to_le_bytes().as_ref(), little_endian);
    assert_eq!(big_endian.len() * 8, S::BITS as usize);
    assert_eq!(
        S::from_be_bytes(S::Bytes::try_from(big_endian).unwrap()),
        sample
    );
    assert_eq!(
        S::from_le_bytes(S::Bytes::try_from(&little_endian).unwrap()),
        sample
    );
}

#[test]
fn signed_integers() {
    check_bytes(-2i8, &[0xfe]);
    check_bytes(0x0102i16, &[0x01, 0x02]);
    check_bytes(I24::new(-2).unwrap(), &[0xff, 0xff, 0xfe]);
    check_bytes(I24::MIN, &[0x80, 0x00, 0x00]);
    check_bytes(0x0102_0304i32, &[0x01, 0x02, 0x03, 0x04]);
}

/// Silence is the middle of the range for unsigned formats, not zero.
#[test]
fn unsigned_integers() {
    check_bytes(u8::SILENCE, &[0x80]);
    check_bytes(u16::SILENCE, &[0x80, 0x00]);
    check_bytes(u32::SILENCE, &[0x80, 0x00, 0x00, 0x00]);
}

/// IEEE 754: 1.0 is `0x3F80_0000` in single and `0x3FF0_0000_0000_0000` in double precision.
#[test]
fn floats() {
    check_bytes(1.0f32, &[0x3f, 0x80, 0x00, 0x00]);
    check_bytes(-1.0f64, &[0xbf, 0xf0, 0, 0, 0, 0, 0, 0]);
}

#[test]
fn nan_payload_is_preserved() {
    let bits = 0x7fc0_1234u32;
    let read = <f32 as Sample>::from_be_bytes(bits.to_be_bytes());
    assert_eq!(Sample::to_be_bytes(read), bits.to_be_bytes());
}

#[test]
fn slice_with_wrong_length() {
    assert!(<I24 as Sample>::Bytes::try_from(&[0u8; 4][..]).is_err());
}
