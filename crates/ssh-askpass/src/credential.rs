//! What the Windows credential prompt shows for one of ssh's prompts: the
//! fixed account line above its password field, and the message above that.

use crate::prompt::password_account;

/// The account line and message for a credential prompt.
#[derive(Debug, PartialEq, Eq)]
pub struct Text {
    /// Shown as fixed text above the password field.
    pub account: String,
    pub message: String,
}

/// What the credential prompt shows for `prompt`, as ssh worded it. The
/// account line names what the secret is for, so the message doesn't repeat
/// it; a prompt of no shape known here is shown whole.
#[must_use]
pub fn text(prompt: &str) -> Text {
    if let Some(account) = password_account(prompt) {
        return Text {
            account: account.into(),
            message: "Enter the password to connect.".into(),
        };
    }
    if let Some(key) = passphrase_key(prompt) {
        return Text {
            account: key.into(),
            message: "Enter the passphrase for this key.".into(),
        };
    }
    Text {
        account: "ssh".into(),
        message: prompt.trim().into(),
    }
}

/* `Enter passphrase for key '<path>':`, named by the key's file name, which
 * is what tells two keys apart at a glance. The path ends at the prompt's
 * closing `':`, since the path itself may hold an apostrophe. */
fn passphrase_key(prompt: &str) -> Option<&str> {
    let (_, rest) = prompt.split_once("passphrase for key '")?;
    let (path, _) = rest.rsplit_once("':")?;
    path.rsplit(['/', '\\'])
        .next()
        .filter(|name| !name.is_empty())
}

#[cfg(test)]
mod tests {
    use super::{Text, text};

    fn shown(account: &str, message: &str) -> Text {
        Text {
            account: account.into(),
            message: message.into(),
        }
    }

    #[test]
    fn names_the_account_a_password_is_for() {
        assert_eq!(
            text("admin@sw01.lan's password: "),
            shown("admin@sw01.lan", "Enter the password to connect.")
        );
    }

    #[test]
    fn names_the_account_a_keyboard_interactive_password_is_for() {
        assert_eq!(
            text("(admin@sw01.lan) Password: "),
            shown("admin@sw01.lan", "Enter the password to connect.")
        );
    }

    #[test]
    fn names_the_key_a_passphrase_is_for() {
        assert_eq!(
            text(r"Enter passphrase for key 'C:\Users\me\.ssh\id_ed25519': "),
            shown("id_ed25519", "Enter the passphrase for this key.")
        );
    }

    #[test]
    fn names_a_key_whose_path_holds_an_apostrophe() {
        assert_eq!(
            text(r"Enter passphrase for key 'C:\Users\o'brien\.ssh\id_ed25519': ").account,
            "id_ed25519"
        );
    }

    #[test]
    fn shows_any_other_prompt_as_ssh_worded_it() {
        assert_eq!(
            text("Verification code: "),
            shown("ssh", "Verification code:")
        );
    }
}
