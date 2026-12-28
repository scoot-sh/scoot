//! The aspect rule against the cases the lab reads too
//! (`lab/tests/fixtures/wallpaper-aspects.json`):
//! the list's grammar, the nearest aspect for an output, and the files
//! beside an image.

use super::*;

#[derive(serde::Deserialize)]
struct Cases {
    parse: Vec<ParseCase>,
    nearest: Vec<NearestCase>,
    files: Vec<FileCase>,
}

#[derive(serde::Deserialize)]
struct ParseCase {
    text: String,
    #[serde(default)]
    aspects: Option<Vec<(u32, u32)>>,
    #[serde(default)]
    error: Option<String>,
}

#[derive(serde::Deserialize)]
struct NearestCase {
    name: String,
    aspects: String,
    output: (u32, u32),
    pick: usize,
}

#[derive(serde::Deserialize)]
struct FileCase {
    image: String,
    aspect: (u32, u32),
    file: String,
}

fn cases() -> Cases {
    serde_json::from_str(include_str!(
        "../../../../lab/tests/fixtures/wallpaper-aspects.json"
    ))
    .expect("the cases parse")
}

#[test]
fn the_list_parses_as_the_shared_cases_say() {
    for case in cases().parse {
        match (parse_list(&case.text), case.aspects, case.error) {
            (Ok(got), Some(want), None) => {
                let got: Vec<(u32, u32)> = got.iter().map(|a| (a.w, a.h)).collect();
                assert_eq!(got, want, "{:?}", case.text);
            }
            (Err(error), None, Some(needle)) => {
                assert!(
                    error.to_string().contains(&needle),
                    "{:?}: {error} should say {needle:?}",
                    case.text
                );
            }
            (got, want, error) => {
                panic!("{:?}: got {got:?}, want {want:?} / {error:?}", case.text)
            }
        }
    }
}

#[test]
fn each_output_takes_the_nearest_aspect_as_the_shared_cases_say() {
    for case in cases().nearest {
        let list = parse_list(&case.aspects).expect("the case's list parses");
        assert_eq!(nearest(&list, case.output), case.pick, "{}", case.name);
    }
}

#[test]
fn the_file_for_an_aspect_sits_beside_the_image() {
    for case in cases().files {
        let aspect = Aspect {
            w: case.aspect.0,
            h: case.aspect.1,
        };
        assert_eq!(file_for(&case.image, aspect), case.file, "{}", case.image);
    }
}

#[test]
fn the_candidates_put_the_image_itself_first_and_each_other_aspect_beside_it() {
    let list = parse_list("16:9,21:9,9:16").unwrap();
    let candidates = Candidates::new("/l/wallpaper.night.webp", &list);
    assert_eq!(candidates.len(), 3);
    assert_eq!(candidates.file(0), "/l/wallpaper.night.webp");
    assert_eq!(candidates.file(1), "/l/wallpaper.night.21x9.webp");
    assert_eq!(candidates.file(2), "/l/wallpaper.night.9x16.webp");
    assert_eq!(candidates.pick((3440, 1440)), 1);
    assert_eq!(candidates.pick((1080, 1920)), 2);
    assert_eq!(candidates.pick((1920, 1080)), 0);
}
