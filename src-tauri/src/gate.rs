//! Whether offline accounts may be made on this computer.
//!
//! An offline account needs one sign-in with a Microsoft account first. A computer that already
//! has an account in the list, of either kind, is past that, and stays past it after the account
//! is removed: a small mark is left in the data folder the first time it is seen to be true.
//!
//! A build without Microsoft sign-in has nothing to sign in with, so it asks for nothing.

use std::path::Path;

use crate::auth::Account;

/// Whether an offline account may be added: `ready` is whether this build can sign in at all.
pub fn open(mark: &Path, accounts: &[Account], ready: bool) -> bool {
	if !ready || mark.exists() {
		return true;
	}
	if accounts.is_empty() {
		return false;
	}
	// whoever is in the list got here by the rule or before it: either way it holds from now on
	let _ = remember(mark);
	true
}

/// Leaves the mark: this computer has signed in, or was playing offline before the rule.
pub fn remember(mark: &Path) -> std::io::Result<()> {
	if let Some(folder) = mark.parent() {
		std::fs::create_dir_all(folder)?;
	}
	std::fs::write(mark, b"")
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::auth;

	fn mark(name: &str) -> std::path::PathBuf {
		let dir = std::env::temp_dir().join(format!("mistinn-gate-{name}-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		dir.join("offline-open")
	}

	#[test]
	fn a_new_install_must_sign_in_first() {
		let mark = mark("new");
		assert!(!open(&mark, &[], true));
		assert!(!mark.exists(), "being refused leaves no mark");
	}

	#[test]
	fn a_sign_in_opens_it_for_good() {
		let mark = mark("signed");
		remember(&mark).unwrap();
		assert!(open(&mark, &[], true), "the account that signed in has been removed since");
	}

	#[test]
	fn whoever_played_offline_before_goes_on() {
		let mark = mark("before");
		let accounts = [auth::offline("Hunter").unwrap()];
		assert!(open(&mark, &accounts, true));
		assert!(open(&mark, &[], true), "and still after removing that account");
	}

	#[test]
	fn a_build_that_cannot_sign_in_asks_for_nothing() {
		let mark = mark("plain");
		assert!(open(&mark, &[], false));
		assert!(!mark.exists());
	}
}
