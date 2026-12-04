package life.shizune.anchorkit;

import java.io.File;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.client.server.IntegratedServer;
import net.minecraft.core.BlockPos;
import net.minecraft.util.Util;
import org.jspecify.annotations.Nullable;

/**
 * Screenshot names that say where they were taken. The game names a screenshot by the time alone; the kit puts the
 * world (or the server) and the block the player stood on after it, as in {@code 2026-12-04_10.11.12_霧宿_120_64_-35.png}.
 * The time stays first, so the files still sort by when they were taken, and the launcher's screenshot wall reads the
 * rest back. Away from a world the name is the game's own.
 */
public final class ShotNames {
	/** The longest world name kept in a file name, in characters. */
	private static final int LONGEST = 40;

	private ShotNames() {
	}

	/** The file for a new screenshot in {@code dir}, or null to leave the name to the game. */
	public static @Nullable File file(final File dir) {
		if (!Kit.get().screenshotNames()) {
			return null;
		}
		Minecraft minecraft = Minecraft.getInstance();
		if (minecraft == null || minecraft.player == null) {
			return null;
		}
		String place = clean(where(minecraft));
		BlockPos at = minecraft.player.blockPosition();
		String stem = Util.getFilenameFormattedDateTime() + (place.isEmpty() ? "" : "_" + place) + "_" + at.getX() + "_" + at.getY() + "_" + at.getZ();
		for (int count = 1;; count++) {
			// a second shot in the same second gets " (2)", which the launcher reads past
			File file = new File(dir, stem + (count == 1 ? "" : " (" + count + ")") + ".png");
			if (!file.exists()) {
				return file;
			}
		}
	}

	/** The world's name, or the server's. */
	private static String where(final Minecraft minecraft) {
		IntegratedServer server = minecraft.getSingleplayerServer();
		if (server != null) {
			return server.getWorldData().getLevelName();
		}
		ServerData remote = minecraft.getCurrentServer();
		return remote != null ? remote.name : "";
	}

	/**
	 * A name safe in a file name on every system: the letters Windows refuses, control characters and the underscore
	 * (which separates the parts) become spaces, runs of spaces one, and it is cut to {@link #LONGEST} characters.
	 */
	public static String clean(final String name) {
		StringBuilder out = new StringBuilder();
		name.codePoints().forEach(c -> out.appendCodePoint(c < 0x20 || "<>:\"/\\|?*_".indexOf(c) >= 0 ? ' ' : c));
		String text = out.toString().replaceAll("\\s+", " ").strip();
		while (text.endsWith(".")) {
			text = text.substring(0, text.length() - 1).strip();
		}
		return text.codePointCount(0, text.length()) <= LONGEST ? text : text.substring(0, text.offsetByCodePoints(0, LONGEST)).strip();
	}
}
