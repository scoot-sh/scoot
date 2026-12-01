use super::wipe;

#[test]
fn every_byte_ends_zero() {
    let mut bytes = [0xA5u8; 4099];
    wipe(&mut bytes);
    assert!(bytes.iter().all(|b| *b == 0));
}

#[test]
fn an_empty_slice_is_a_no_op() {
    let mut bytes: [u8; 0] = [];
    wipe(&mut bytes);
}

#[test]
fn only_the_given_window_is_touched() {
    let mut bytes = [7u8; 16];
    wipe(&mut bytes[4..12]);
    assert_eq!(&bytes[..4], &[7; 4]);
    assert!(bytes[4..12].iter().all(|b| *b == 0));
    assert_eq!(&bytes[12..], &[7; 4]);
}
