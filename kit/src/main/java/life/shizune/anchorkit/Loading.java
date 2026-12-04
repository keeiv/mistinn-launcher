package life.shizune.anchorkit;

/**
 * How far the game has loaded, told to the launcher through the log: a line {@code [anchorkit] loading 40%} at each
 * tenth of the first loading screen, and {@code [anchorkit] ready} once it fades out, the game then taking input. The
 * launcher shows the share under its play button and steps aside when the game is ready. Later loading screens (a
 * resource pack switched on) are the game's own business and say nothing.
 */
public final class Loading {
	/** The tenth last told, -1 before the first. */
	private static int told = -1;
	/** Whether the game has been told ready. */
	private static boolean ready;

	private Loading() {
	}

	/** The first loading screen is at {@code progress} (0 to 1). */
	public static void progress(final float progress) {
		if (ready || !Kit.get().reportLoading()) {
			return;
		}
		int tenth = Math.max(0, Math.min(9, (int) (progress * 10)));
		if (tenth > told) {
			told = tenth;
			Kit.LOGGER.info("[anchorkit] loading {}%", tenth * 10);
		}
	}

	/** The first loading screen is fading out: the game is ready. */
	public static void done() {
		if (ready || !Kit.get().reportLoading()) {
			return;
		}
		ready = true;
		Kit.LOGGER.info("[anchorkit] ready");
	}

	/** Whether the game has been told ready. */
	public static boolean isReady() {
		return ready;
	}
}
