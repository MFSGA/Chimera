use rfd::{MessageButtons, MessageDialog, MessageLevel};
use rust_i18n::t;

pub fn panic_dialog(msg: &str) {
    let msg = format!("{}\n\n{}", msg, t!("dialog.panic"));
    MessageDialog::new()
        .set_level(MessageLevel::Error)
        .set_title("Clash Chimera Crash")
        .set_description(msg.as_str())
        .set_buttons(MessageButtons::Ok)
        .show();
}

pub fn error_dialog<T: Into<String>>(msg: T) {
    MessageDialog::new()
        .set_level(MessageLevel::Error)
        .set_title("Clash Chimera Error")
        .set_description(msg.into())
        .set_buttons(MessageButtons::Ok)
        .show();
}
