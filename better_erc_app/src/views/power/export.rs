//! Saves the diagram to a file.

use crate::session::Session;
use crate::task;
use ve_dash::Message;
use ve_theme::Tone;

/// Asks where to save `svg` and writes it there, both off the UI thread; `name` is the file name offered
pub(super) fn save(session: &Session, name: String, svg: String) {
    let asked = rfd::AsyncFileDialog::new()
        .set_title("Save the power diagram")
        .set_file_name(name)
        .add_filter("SVG", &["svg"])
        .save_file();
    let speaker = session.speaker();
    let started = task::spawn("berc-save-svg", move || {
        let Some(file) = pollster::block_on(asked) else {
            return;
        };
        let path = file.path();
        speaker.say(match std::fs::write(path, svg) {
            Ok(()) => Message::new(Tone::Good, format!("Saved {}", path.display())),
            Err(e) => Message::new(Tone::Crit, format!("{} was not saved: {e}", path.display())),
        });
    });
    if let Err(e) = started {
        let text = format!("The file dialog does not open: {e}");
        session.say(Message::new(Tone::Crit, text));
    }
}
