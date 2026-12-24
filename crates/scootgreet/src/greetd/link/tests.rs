use super::*;
use scoot_rt::test_support::hang_up;

fn pair() -> (Link, UnixStream) {
    let (ours, theirs) = UnixStream::pair().unwrap();
    ours.set_nonblocking(true).unwrap();
    (Link::new(ours), theirs)
}

fn framed(body: &str) -> Vec<u8> {
    let mut bytes = (body.len() as u32).to_ne_bytes().to_vec();
    bytes.extend(body.as_bytes());
    bytes
}

const PROMPT: &str =
    r#"{"type":"auth_message","auth_message_type":"secret","auth_message":"Password: "}"#;

#[test]
fn a_response_in_any_pieces_is_one_response() {
    let (mut link, mut greetd) = pair();
    assert!(link.recv().unwrap().is_none(), "nothing yet, and no wait");
    for byte in framed(PROMPT) {
        assert!(link.recv().unwrap().is_none());
        greetd.write_all(&[byte]).unwrap();
    }
    assert!(matches!(
        link.recv().unwrap(),
        Some(Response::AuthMessage { .. })
    ));
    assert!(link.recv().unwrap().is_none());
}

#[test]
fn two_responses_at_once_are_two() {
    let (mut link, mut greetd) = pair();
    let mut both = framed(r#"{"type":"success"}"#);
    both.extend(framed(PROMPT));
    greetd.write_all(&both).unwrap();
    assert_eq!(link.recv().unwrap(), Some(Response::Success));
    assert!(matches!(
        link.recv().unwrap(),
        Some(Response::AuthMessage { .. })
    ));
}

#[test]
fn an_end_a_cut_frame_and_a_frame_over_the_cap_are_errors() {
    let (mut link, greetd) = pair();
    hang_up(greetd);
    assert!(matches!(link.recv(), Err(Error::Closed)));

    let (mut link, mut greetd) = pair();
    greetd.write_all(&framed(PROMPT)[..9]).unwrap();
    hang_up(greetd);
    assert!(matches!(link.recv(), Err(Error::Truncated)));

    let (mut link, mut greetd) = pair();
    greetd.write_all(&u32::MAX.to_ne_bytes()).unwrap();
    assert!(matches!(link.recv(), Err(Error::Decode(_))));
    assert_eq!(link.body.capacity(), 0, "no room was made for it");

    let (mut link, mut greetd) = pair();
    greetd.write_all(&framed("")).unwrap();
    assert!(
        matches!(link.recv(), Err(Error::Decode(_))),
        "an empty body"
    );
}

#[test]
fn a_greetd_that_stopped_reading_is_an_error_not_a_wait() {
    let (mut link, _greetd) = pair();
    let frame = vec![7; 4096];
    let refused = (0..4096).find_map(|_| link.send_raw(&frame).err());
    assert!(matches!(refused, Some(Error::Io(_))));
}

#[test]
fn connecting_to_nothing_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    assert!(Link::connect(&dir.path().join("none")).is_err());
    let path = scoot_rt::test_support::socket_path(dir.path(), "g");
    let _listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
    assert!(Link::connect(&path).is_ok());
}
