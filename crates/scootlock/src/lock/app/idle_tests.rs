use super::IDLE_CLEAR;

/// The documented time. The live test that types a password and walks away
/// sleeps just past it, so it would not notice a shorter one.
#[test]
fn a_half_typed_password_is_kept_for_ten_seconds() {
    assert_eq!(IDLE_CLEAR, std::time::Duration::from_secs(10));
}
