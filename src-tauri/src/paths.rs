//! Where the launcher keeps things: %APPDATA%\.mistinn on Windows, ~/.mistinn elsewhere.

use std::path::PathBuf;

/// The launcher's own folder.
pub fn root() -> PathBuf {
	let base = std::env::var_os("APPDATA")
		.map(PathBuf::from)
		.or_else(|| std::env::var_os("HOME").map(PathBuf::from))
		.unwrap_or_else(|| PathBuf::from("."));
	base.join(".mistinn")
}

/// Where the game's libraries are kept.
pub fn libraries() -> PathBuf {
	root().join("libraries")
}

/// Where the game's assets are kept.
pub fn assets() -> PathBuf {
	root().join("assets")
}

/// Where each game version's description and jar are kept.
pub fn versions() -> PathBuf {
	root().join("versions")
}

/// Where the last answers of the services a start asks are kept.
pub fn answers() -> PathBuf {
	root().join("answers")
}

/// Where the Java runtimes are installed.
pub fn runtimes() -> PathBuf {
	root().join("runtimes")
}

/// The game folder of one instance.
pub fn instance(id: &str) -> PathBuf {
	root().join("instances").join(id)
}

/// The launcher's settings file.
pub fn config_file() -> PathBuf {
	root().join("launcher.json")
}

/// The encrypted accounts file.
pub fn accounts_file() -> PathBuf {
	root().join("accounts.dat")
}

/// The mark that offline accounts may be made here (see `gate`).
pub fn offline_mark() -> PathBuf {
	root().join("offline-open")
}

/// Where world backups are kept, one folder per instance.
pub fn backups() -> PathBuf {
	root().join("backups")
}

/// Where exported problem reports are written.
pub fn reports() -> PathBuf {
	root().join("reports")
}

/// The file that remembers which downloaded files have been checked against their hashes.
pub fn verified_file() -> PathBuf {
	root().join("verified.json")
}

/// The file each instance's play time is kept in.
pub fn playtime_file() -> PathBuf {
	root().join("playtime.json")
}

/// Path of a Maven artifact ("group:name:version[:classifier]") under the libraries folder.
pub fn maven_path(coordinate: &str) -> Option<PathBuf> {
	let (coordinate, extension) = match coordinate.split_once('@') {
		Some((c, ext)) => (c, ext),
		None => (coordinate, "jar"),
	};
	let parts: Vec<&str> = coordinate.split(':').collect();
	if parts.len() < 3 {
		return None;
	}
	let group = parts[0].replace('.', "/");
	let name = parts[1];
	let version = parts[2];
	let file = match parts.get(3) {
		Some(classifier) => format!("{name}-{version}-{classifier}.{extension}"),
		None => format!("{name}-{version}.{extension}"),
	};
	Some(PathBuf::from(group).join(name).join(version).join(file))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn maven_paths() {
		assert_eq!(
			maven_path("net.fabricmc:fabric-loader:0.20.1").unwrap(),
			PathBuf::from("net/fabricmc/fabric-loader/0.20.1/fabric-loader-0.20.1.jar")
		);
		assert_eq!(
			maven_path("org.lwjgl:lwjgl:3.4.3:natives-windows").unwrap(),
			PathBuf::from("org/lwjgl/lwjgl/3.4.3/lwjgl-3.4.3-natives-windows.jar")
		);
	}
}
