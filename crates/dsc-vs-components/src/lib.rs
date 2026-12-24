//! The decisions behind the `Dotfiles.Windows/VSComponents` DSC resource,
//! which keeps a list of components installed in one Visual Studio
//! installation, or uninstalled. Reading what `vswhere` prints and judging
//! the installer's exit code are pure here; running either is the caller's
//! concern.

mod installer;
mod unsettled;
mod vswhere;

pub use installer::{Modified, modified, modify_args};
pub use unsettled::{NoInstallation, Unsettled, unsettled};
pub use vswhere::{Installation, installation, installations};
