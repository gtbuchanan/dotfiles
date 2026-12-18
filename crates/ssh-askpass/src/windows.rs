//! The Windows side: the Windows Security credential prompt for a secret,
//! and a task dialog for a host-key question. Both are system dialogs, so
//! they follow the system's look, and need no runtime to start.

use crate::app::Dialog;
use crate::credential;
use std::ffi::c_void;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{ERROR_CANCELLED, ERROR_SUCCESS, HWND};
use windows_sys::Win32::Security::Credentials::{
    CRED_PACK_GENERIC_CREDENTIALS, CREDUI_INFOW, CREDUIWIN_GENERIC, CREDUIWIN_IN_CRED_ONLY,
    CredPackAuthenticationBufferW, CredUIPromptForWindowsCredentialsW,
    CredUnPackAuthenticationBufferW,
};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::Console::GetConsoleWindow;
use windows_sys::Win32::UI::Controls::{
    TASKDIALOGCONFIG, TD_WARNING_ICON, TDCBF_NO_BUTTON, TDCBF_YES_BUTTON, TaskDialogIndirect,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{IDNO, IDYES};

/// The system's own dialogs.
pub struct WindowsDialog;

impl Dialog for WindowsDialog {
    /* No is the default button, so Enter, or a dialog closed any other way,
     * never accepts a key. The question is the body text, wrapped, so the
     * fingerprint stays whole. */
    fn confirm(&self, question: &str) -> bool {
        let title = wide("SSH");
        let instruction = wide("Trust this host key?");
        let content = wide(question);
        let mut config: TASKDIALOGCONFIG = unsafe { std::mem::zeroed() };
        config.cbSize = u32::try_from(size_of::<TASKDIALOGCONFIG>()).unwrap_or(0);
        config.hwndParent = owner();
        config.pszWindowTitle = title.as_ptr();
        config.pszMainInstruction = instruction.as_ptr();
        config.pszContent = content.as_ptr();
        config.Anonymous1.pszMainIcon = TD_WARNING_ICON;
        config.dwCommonButtons = TDCBF_YES_BUTTON | TDCBF_NO_BUTTON;
        config.nDefaultButton = IDNO;
        let mut pressed = 0;
        /* SAFETY: the config and the strings it points at outlive the call,
         * and the result is written to a live integer. */
        let result = unsafe {
            TaskDialogIndirect(&raw const config, &raw mut pressed, null_mut(), null_mut())
        };
        /* Declined either way, but said, so a dialog that never appeared
         * isn't mistaken for a key the user turned down. */
        if result != 0 {
            eprintln!(
                "ssh-askpass: could not show the host-key dialog (HRESULT {result:#010x}); declining"
            );
        }
        result == 0 && pressed == IDYES
    }

    fn secret(&self, prompt: &str) -> Option<String> {
        prompt_credential(&credential::text(prompt))
    }
}

/* The credential prompt limited to one credential, the account named, so it
 * shows that account as fixed text above a password field alone. */
fn prompt_credential(text: &credential::Text) -> Option<String> {
    let Some(packed) = pack(&text.account) else {
        eprintln!("ssh-askpass: could not prepare the credential prompt");
        return None;
    };
    let caption = wide("SSH");
    let message = wide(&text.message);
    let info = CREDUI_INFOW {
        cbSize: u32::try_from(size_of::<CREDUI_INFOW>()).ok()?,
        hwndParent: owner(),
        pszMessageText: message.as_ptr(),
        pszCaptionText: caption.as_ptr(),
        hbmBanner: null_mut(),
    };
    let mut package = 0;
    let mut out: *mut c_void = null_mut();
    let mut out_size = 0;
    /* SAFETY: every pointer is to a live value or buffer of the size given;
     * the output buffer is the system's, freed below. */
    let result = unsafe {
        CredUIPromptForWindowsCredentialsW(
            &raw const info,
            0,
            &raw mut package,
            packed.as_ptr().cast(),
            u32::try_from(packed.len()).ok()?,
            &raw mut out,
            &raw mut out_size,
            null_mut(),
            CREDUIWIN_GENERIC | CREDUIWIN_IN_CRED_ONLY,
        )
    };
    if result != ERROR_SUCCESS {
        if result != ERROR_CANCELLED {
            eprintln!("ssh-askpass: could not show the credential prompt (error {result})");
        }
        return None;
    }
    let secret = unpack(out, out_size);
    /* SAFETY: `out` is the `out_size` bytes the prompt allocated with the
     * COM allocator, which nothing else holds. The secret in it is wiped
     * before the memory goes back. */
    unsafe {
        wipe(out.cast(), out_size as usize);
        CoTaskMemFree(out);
    }
    secret.filter(|secret| !secret.is_empty())
}

/* A generic credential for `account` with no password, which the prompt
 * shows as its one tile. */
fn pack(account: &str) -> Option<Vec<u8>> {
    let account = wide(account);
    let password = wide("");
    let mut size = 0;
    /* SAFETY: a null buffer asks only for the size it needs. */
    unsafe {
        CredPackAuthenticationBufferW(
            CRED_PACK_GENERIC_CREDENTIALS,
            account.as_ptr(),
            password.as_ptr(),
            null_mut(),
            &raw mut size,
        );
    }
    let mut packed = vec![0; size as usize];
    /* SAFETY: the buffer holds the `size` bytes asked for. */
    let packed_ok = unsafe {
        CredPackAuthenticationBufferW(
            CRED_PACK_GENERIC_CREDENTIALS,
            account.as_ptr(),
            password.as_ptr(),
            packed.as_mut_ptr(),
            &raw mut size,
        )
    };
    (packed_ok != 0).then_some(packed)
}

/* The password in the prompt's output buffer, with the copy it was read
 * into wiped. */
fn unpack(buffer: *const c_void, size: u32) -> Option<String> {
    /* Characters, with room past CredUI's own limits: 513 for a user name,
     * 337 for a domain, 256 for a password. */
    const USER: u32 = 514;
    const DOMAIN: u32 = 338;
    const PASSWORD: u32 = 1024;
    let mut user = [0u16; USER as usize];
    let mut domain = [0u16; DOMAIN as usize];
    let mut password = [0u16; PASSWORD as usize];
    let (mut user_len, mut domain_len, mut password_len) = (USER, DOMAIN, PASSWORD);
    /* SAFETY: each output buffer holds the number of characters given. */
    let unpacked = unsafe {
        CredUnPackAuthenticationBufferW(
            0,
            buffer,
            size,
            user.as_mut_ptr(),
            &raw mut user_len,
            domain.as_mut_ptr(),
            &raw mut domain_len,
            password.as_mut_ptr(),
            &raw mut password_len,
        )
    };
    let end = password
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(password.len());
    let secret = (unpacked != 0).then(|| String::from_utf16_lossy(&password[..end]));
    /* SAFETY: the array is this function's own. */
    unsafe { wipe(password.as_mut_ptr().cast(), size_of_val(&password)) };
    secret
}

/* Zeroes `len` bytes at `bytes` with volatile writes, which the optimizer
 * can't drop as dead stores. */
unsafe fn wipe(bytes: *mut u8, len: usize) {
    for offset in 0..len {
        /* SAFETY: the caller hands over `len` writable bytes. */
        unsafe { bytes.add(offset).write_volatile(0) };
    }
}

/* The console window, as the dialogs' owner. ssh starts this process, which
 * holds no right to take the foreground, so a dialog with no owner can open
 * behind the terminal. Under Windows Terminal the console window is a
 * pseudo-console window the terminal owns, so a dialog it owns comes up in
 * front of the terminal. Null where there's no console, as before. */
fn owner() -> HWND {
    /* SAFETY: takes nothing and returns a handle, or null. */
    unsafe { GetConsoleWindow() }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}
