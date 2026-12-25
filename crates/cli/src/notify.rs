use anyhow::Result;
use mac_notification_sys::{
    MainButton, Notification, NotificationResponse, get_bundle_identifier_or_default,
    set_application,
};

use crate::{Cmd, Ctx, Notify, Open};

impl Cmd for Notify {
    fn run(self, ctx: Ctx) -> Result<()> {
        let bundle = get_bundle_identifier_or_default("headlock");
        set_application(&bundle)?;

        let response = Notification::new()
            .title("headlock")
            .message("Time to headlock!")
            .main_button(MainButton::SingleAction("Open"))
            .send()?;

        if let NotificationResponse::ActionButton(_) = response {
            Open { when: None }.run(ctx)?;
        }

        Ok(())
    }
}
