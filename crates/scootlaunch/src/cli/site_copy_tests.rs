//! The help text the docs site checks its `scootlaunch` examples against: it
//! takes no command word (flags only), then its help page.

#[test]
fn it_takes_no_command_word() {
    let argv: Vec<String> = ["scootlaunch", "zz-not-a-command"]
        .map(str::to_owned)
        .to_vec();
    assert!(super::parse_args(&argv).is_err());
}

#[test]
fn help_text_matches_its_site_copy() {
    let mut text = scoot_look::site_export::render_commands(&[("scootlaunch", Vec::new())]);
    text.push_str(super::HELP);
    scoot_look::site_export::pin(
        env!("CARGO_MANIFEST_DIR"),
        "site/cli-help/scootlaunch.txt",
        &text,
    );
}
