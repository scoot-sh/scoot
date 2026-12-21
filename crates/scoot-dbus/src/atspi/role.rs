//! Roles, as `AtspiRole` numbers them (`atspi-constants.h`): the ones a
//! login or lock screen has.

pub const ALERT: u32 = 2;
pub const COMBO_BOX: u32 = 11;
pub const DIALOG: u32 = 16;
pub const FRAME: u32 = 23;
pub const LABEL: u32 = 29;
pub const LIST: u32 = 31;
pub const LIST_ITEM: u32 = 32;
pub const MENU: u32 = 33;
pub const MENU_ITEM: u32 = 35;
pub const PANEL: u32 = 39;
pub const PASSWORD_TEXT: u32 = 40;
pub const PUSH_BUTTON: u32 = 43;
pub const STATUS_BAR: u32 = 54;
pub const HEADING: u32 = 83;
pub const APPLICATION: u32 = 75;
pub const ENTRY: u32 = 79;
pub const LIST_BOX: u32 = 98;
pub const NOTIFICATION: u32 = 101;

/// The role's name as `atspi_role_get_name` gives it.
pub fn name(role: u32) -> &'static str {
    match role {
        ALERT => "alert",
        COMBO_BOX => "combo box",
        DIALOG => "dialog",
        FRAME => "frame",
        LABEL => "label",
        LIST => "list",
        LIST_ITEM => "list item",
        MENU => "menu",
        MENU_ITEM => "menu item",
        PANEL => "panel",
        PASSWORD_TEXT => "password text",
        PUSH_BUTTON => "push button",
        STATUS_BAR => "status bar",
        HEADING => "heading",
        APPLICATION => "application",
        ENTRY => "entry",
        LIST_BOX => "list box",
        NOTIFICATION => "notification",
        _ => "unknown",
    }
}
