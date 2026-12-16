use super::*;

const PNG: &[u8] = &[
    0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13, b'I', b'H', b'D', b'R', 0, 0, 0,
    1, 0, 0, 0, 1, 8, 2, 0, 0, 0, 0x90, 0x77, 0x53, 0xde, 0, 0, 0, 12, b'I', b'D', b'A', b'T',
    0x08, 0xd7, 0x63, 0xf8, 0xcf, 0xc0, 0x00, 0x00, 0x03, 0x01, 0x01, 0x00, 0x18, 0xdd, 0x8d, 0xb0,
    0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xae, 0x42, 0x60, 0x82,
];

#[test]
fn each_size_gets_its_picture_and_a_gone_size_gives_its_up() {
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join("real.png");
    std::fs::write(&real, PNG).unwrap();
    let link = dir.path().join("wall");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let mut wallpaper = Wallpaper::new(Some(link));
    assert!(wallpaper.owed((1920, 1080)) && !wallpaper.owed((0, 0)));
    wallpaper.make(&[(1920, 1080), (800, 600)]).unwrap();
    assert!(wallpaper.of((1920, 1080)).is_some() && !wallpaper.owed((800, 600)));
    wallpaper.make(&[(800, 600)]).unwrap();
    assert!(wallpaper.owed((1920, 1080)));
}

#[test]
fn a_picture_that_cannot_be_used_is_said_once() {
    let dir = tempfile::tempdir().unwrap();
    let text = dir.path().join("text");
    std::fs::write(&text, "not a picture").unwrap();
    for path in [text, dir.path().join("none"), dir.path().to_owned()] {
        let mut wallpaper = Wallpaper::new(Some(path));
        assert!(wallpaper.make(&[(10, 10)]).is_err());
        assert!(!wallpaper.owed((10, 10)), "and not tried again");
    }
    assert!(!Wallpaper::default().owed((10, 10)), "none was asked for");
}
