package life.shizune.anchorkit;

import java.nio.charset.StandardCharsets;
import java.util.HexFormat;
import org.jspecify.annotations.Nullable;

/**
 * World names the launcher hands over on the command line. Java on Windows reads its arguments in the system's own
 * code page, so a world folder named in letters that page lacks ("正面交鋒" on a system set to English) arrives as
 * question marks and the game finds no such world. The launcher therefore writes such a name as {@link #PREFIX}
 * followed by the hexadecimal of its UTF-8 bytes, plain letters and digits any code page carries, and the kit turns
 * it back before the game looks the world up. A name without the prefix is left as it came.
 *
 * <p>This is how the launcher and the kit speak to each other, not a fix to switch off: it has no setting.
 */
public final class WorldNames {
	/** What a name written out in hexadecimal starts with; the launcher's worlds.rs writes the same. */
	public static final String PREFIX = "anchorkit-utf8-";

	/** The last name read back from the launcher's writing, for the self-test; null until there is one. */
	private static volatile @Nullable String last;

	private WorldNames() {
	}

	/** The last name read back from the launcher's writing; null until there is one. */
	public static @Nullable String last() {
		return last;
	}

	/** The world folder meant by what the launcher handed over. */
	public static @Nullable String decode(final @Nullable String given) {
		if (given == null || !given.startsWith(PREFIX)) {
			return given;
		}
		try {
			String world = new String(HexFormat.of().parseHex(given.substring(PREFIX.length())), StandardCharsets.UTF_8);
			last = world;
			return world;
		} catch (IllegalArgumentException e) {
			// not the launcher's writing after all: the game is given it as it came
			return given;
		}
	}
}
