use std::collections::{BTreeMap, HashMap};

use serde::Deserialize;

use super::{key_paths, render_key_paths};

#[allow(dead_code)]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    layout: Option<Layout>,
    #[serde(default)]
    outputs: Vec<Output>,
    #[serde(default)]
    binds: HashMap<String, toml::Value>,
    #[serde(default, rename = "window-title")]
    window_title: Option<String>,
    #[serde(default)]
    exec: BTreeMap<String, Exec>,
    #[serde(default)]
    picky: Option<Picky>,
    #[serde(default)]
    mode: Option<Mode>,
}

#[allow(dead_code)]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Layout {
    gap: u32,
    #[serde(default)]
    center: bool,
}

#[allow(dead_code)]
#[derive(Deserialize)]
struct Output {
    name: String,
    #[serde(default)]
    scale: Option<f64>,
}

#[allow(dead_code)]
#[derive(Deserialize)]
struct Exec {
    command: String,
    #[serde(default)]
    interval: u64,
}

/// Refuses every placeholder: its own subtree is lost, the rest is not.
#[allow(dead_code)]
#[derive(Deserialize)]
struct Picky {
    #[serde(deserialize_with = "never")]
    first: String,
    second: String,
}

fn never<'de, D: serde::Deserializer<'de>>(_: D) -> Result<String, D::Error> {
    Err(serde::de::Error::custom("never"))
}

#[allow(dead_code)]
#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Mode {
    Fill,
    Fit,
}

fn paths() -> Vec<String> {
    key_paths::<File>()
}

#[test]
fn every_declared_field_is_a_key_path_under_its_serialized_name() {
    let paths = paths();
    for expected in [
        "layout",
        "layout.gap",
        "layout.center",
        "window-title",
        "mode",
    ] {
        assert!(
            paths.iter().any(|path| path == expected),
            "{expected} in {paths:?}"
        );
    }
    assert!(!paths.iter().any(|path| path == "window_title"));
}

#[test]
fn an_array_of_tables_adds_no_segment() {
    let paths = paths();
    assert!(paths.iter().any(|path| path == "outputs.name"));
    assert!(paths.iter().any(|path| path == "outputs.scale"));
}

#[test]
fn a_map_key_is_a_star_and_an_undeclared_value_is_a_double_star() {
    let paths = paths();
    assert!(paths.iter().any(|path| path == "binds.*"));
    assert!(paths.iter().any(|path| path == "binds.*.**"));
    assert!(paths.iter().any(|path| path == "exec.*.command"));
    assert!(paths.iter().any(|path| path == "exec.*.interval"));
}

#[test]
fn a_leaf_that_refuses_the_placeholder_keeps_its_name_and_its_siblings() {
    let paths = paths();
    assert!(paths.iter().any(|path| path == "picky.first"));
    assert!(paths.iter().any(|path| path == "picky.second"));
}

#[test]
fn an_enum_value_is_a_leaf_not_a_key() {
    let paths = paths();
    assert!(
        !paths.iter().any(|path| path.starts_with("mode.")),
        "{paths:?}"
    );
}

#[allow(dead_code)]
#[derive(Deserialize)]
struct Shapes {
    #[serde(default)]
    before: Option<Mode>,
    shape: Shape,
    after: Output,
}

#[allow(dead_code)]
#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Shape {
    Plain,
    RoundedBox { radius: u32, side: Side },
    Like(Layout),
    Pair(u32, u32),
    Refusing(Never),
    Last { end: u32 },
}

#[allow(dead_code)]
#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Side {
    All,
    Only { edge: String },
}

/// Refuses any placeholder.
struct Never;

impl<'de> Deserialize<'de> for Never {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        never(deserializer).map(|_| Self)
    }
}

#[test]
fn every_variant_that_holds_data_is_a_key_with_its_fields_below_it() {
    assert_eq!(
        key_paths::<Shapes>(),
        [
            "after",
            "after.name",
            "after.scale",
            "before",
            "shape",
            "shape.last",
            "shape.last.end",
            "shape.like",
            "shape.like.center",
            "shape.like.gap",
            "shape.pair",
            "shape.refusing",
            "shape.rounded-box",
            "shape.rounded-box.radius",
            "shape.rounded-box.side",
            "shape.rounded-box.side.only",
            "shape.rounded-box.side.only.edge",
        ]
    );
}

/// Each refuses some of its variants: the first, the last, all of them, one
/// only once the whole value is read, and two that only the struct around
/// the enum refuses.
#[allow(dead_code)]
#[derive(Deserialize)]
struct Choosy {
    first: RefusesFirst,
    last: RefusesLast,
    #[serde(default)]
    all: Option<RefusesAll>,
    #[serde(deserialize_with = "not_tall")]
    checked: Checked,
    #[serde(deserialize_with = "only_ends")]
    around: Around,
    end: Output,
}

#[allow(dead_code)]
#[derive(Deserialize)]
enum RefusesFirst {
    A(Never),
    B {
        b: u32,
    },
    /// Taken, but for one field: that field is left out, not the variant.
    C {
        #[serde(default)]
        refused: Option<Never>,
        c: Output,
    },
}

#[allow(dead_code)]
#[derive(Deserialize)]
enum RefusesLast {
    A { a: u32 },
    B(Never),
}

#[allow(dead_code)]
#[derive(Deserialize)]
enum RefusesAll {
    A(Never),
    B(Never),
}

#[derive(Deserialize)]
enum Checked {
    Short { s: u32 },
    Tall { t: u32 },
    Wide { w: u32 },
}

fn not_tall<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Checked, D::Error> {
    match Checked::deserialize(deserializer)? {
        Checked::Tall { t } => Err(serde::de::Error::custom(t)),
        Checked::Short { s: n } | Checked::Wide { w: n } if n == 0 => {
            Err(serde::de::Error::custom(n))
        }
        checked => Ok(checked),
    }
}

#[derive(Deserialize)]
struct Around {
    kind: Kind,
}

#[allow(dead_code)]
#[derive(Deserialize)]
enum Kind {
    A { a: u32 },
    B { b: u32 },
    C { c: u32 },
    D { d: u32 },
}

/// Fails at the struct's path, which does not name the enum inside it.
fn only_ends<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Around, D::Error> {
    let around = Around::deserialize(deserializer)?;
    match around.kind {
        Kind::B { .. } | Kind::C { .. } => Err(serde::de::Error::custom("a middle kind")),
        Kind::A { .. } | Kind::D { .. } => Ok(around),
    }
}

#[test]
fn a_variant_that_refuses_the_walk_hides_no_other_key() {
    let paths = key_paths::<Choosy>();
    for expected in [
        "first.A",
        "first.B.b",
        "first.C.refused",
        "first.C.c.name",
        "last.A.a",
        "last.B",
        "all",
        "all.A",
        "all.B",
        "checked.Short.s",
        "checked.Tall.t",
        "checked.Wide.w",
        "around.kind.A.a",
        "around.kind.B.b",
        "around.kind.C.c",
        "around.kind.D.d",
        "end.name",
    ] {
        assert!(
            paths.iter().any(|path| path == expected),
            "{expected} in {paths:?}"
        );
    }
}

#[test]
fn a_command_tree_that_disagrees_with_the_parser_fails() {
    // The parser: `app daemon`, `app msg windows`.
    let refused = |args: &[&str]| !matches!(args, ["daemon" | "msg"] | ["msg", "windows"]);
    let agrees = |tree: &[(&str, Vec<&str>)]| {
        std::panic::catch_unwind(|| super::check_commands(tree, refused)).is_ok()
    };
    assert!(agrees(&[
        ("app", vec!["daemon", "msg"]),
        ("app msg", vec!["windows"]),
    ]));
    // A listed word the parser refuses.
    assert!(!agrees(&[
        ("app", vec!["daemon", "msg"]),
        ("app msg", vec!["windows", "daemon"]),
    ]));
    // A word listed for one command only, though another takes it too.
    assert!(!agrees(&[
        ("app", vec!["msg"]),
        ("app msg", vec!["windows"]),
        ("app x", vec!["daemon"])
    ]));
    // A command that takes any word.
    assert!(
        std::panic::catch_unwind(|| super::check_commands(&[("app", vec!["msg"])], |_| false))
            .is_err()
    );
}

#[test]
fn rendering_writes_one_sorted_path_per_line() {
    let text = render_key_paths(&paths());
    let lines: Vec<&str> = text.lines().collect();
    let mut sorted = lines.clone();
    sorted.sort_unstable();
    assert_eq!(lines, sorted);
    assert!(text.ends_with('\n'));
}

/// `pin` against a scratch tree: `manifest` stands where a crate's
/// manifest dir would, two levels under the "repository".
fn scratch_pin(committed: Option<&str>, content: &str) -> std::thread::Result<()> {
    let dir = tempfile::tempdir().expect("a scratch dir");
    let manifest = dir.path().join("crates/app");
    std::fs::create_dir_all(&manifest).expect("the manifest dir");
    if let Some(committed) = committed {
        std::fs::write(dir.path().join("copy.txt"), committed).expect("the copy");
    }
    let manifest = manifest.to_str().expect("a UTF-8 path").to_owned();
    let content = content.to_owned();
    std::panic::catch_unwind(move || super::pin(&manifest, "copy.txt", &content))
}

#[test]
fn a_current_site_copy_passes_and_a_stale_or_missing_one_fails() {
    if std::env::var_os(super::UPDATE_VAR).is_some() {
        // Refreshing: `pin` writes instead of comparing.
        return;
    }
    assert!(scratch_pin(Some("same\n"), "same\n").is_ok());
    assert!(scratch_pin(Some("old\n"), "new\n").is_err());
    assert!(scratch_pin(None, "new\n").is_err());
}

#[test]
fn rendered_pages_each_open_with_their_command_and_end_a_line() {
    use std::borrow::Cow;
    let text = super::render_pages([
        ("app", Cow::Borrowed("USAGE: app msg\n")),
        ("app msg", Cow::Borrowed("    windows")),
    ]);
    assert_eq!(
        text,
        "@@ page: app\nUSAGE: app msg\n@@ page: app msg\n    windows\n"
    );
}

#[test]
fn a_command_tree_renders_one_line_per_command() {
    let text = super::render_commands(&[("app", vec!["daemon", "msg"]), ("app msg", vec![])]);
    assert_eq!(
        text,
        "@@ commands: app: daemon msg\n@@ commands: app msg:\n"
    );
}
