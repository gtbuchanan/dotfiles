//! Refuses commands an agent session must not run: anything that prints a
//! vault secret onto stdout, where it becomes a permanent part of the
//! transcript, and anything that ends PowerShell processes by name, which
//! reaches every pwsh on the machine rather than the one that was meant.

pub mod claude;
pub mod decide;
pub mod denial;
pub mod parse;
pub mod termination;
pub mod vault;
