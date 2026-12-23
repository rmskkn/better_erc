/// The launcher names the app as its window does, so the dock groups them and the icon shows
#[test]
fn the_desktop_file_matches_the_app_id() {
    let entry = include_str!("../../deploy/better_erc.desktop");
    for key in ["StartupWMClass", "Icon", "Exec"] {
        let line = format!("{key}={}", better_erc_app::APP_ID);
        assert!(entry.lines().any(|l| l == line), "no line {line}");
    }
}
