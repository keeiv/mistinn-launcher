package life.shizune.anchorkit;

import java.io.IOException;
import java.io.Reader;
import java.nio.IntBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Properties;
import org.jspecify.annotations.Nullable;
import org.lwjgl.sdl.SDLVideo;
import org.lwjgl.sdl.SDL_Rect;
import org.lwjgl.system.MemoryStack;

/**
 * Where the game's window was left: its place and size when it was last neither maximised nor full screen, and
 * whether it was maximised. Kept in {@code config/anchorkit-window.properties} and put back at the next start, fitted
 * to the screens there are then, so a window left on a screen since unplugged comes back on the main one.
 */
public final class WindowMemory {
	/** The smallest window the game allows. */
	public static final int MIN_WIDTH = 320;
	/** The smallest window the game allows. */
	public static final int MIN_HEIGHT = 240;
	/** How much of the window's top edge must lie on a screen for it to be taken hold of there. */
	public static final int GRIP = 64;
	/** Room left above the window for its title bar, which sits outside the place the system reports. */
	public static final int TITLE = 32;
	/** The file, in the game's config folder. */
	private static final String FILE = "anchorkit-window.properties";

	private WindowMemory() {
	}

	/** A window's place and size, and whether it was maximised. */
	public record Placement(int x, int y, int width, int height, boolean maximised) {
	}

	/** The part of a screen a window may use: the screen less the taskbar and the like. */
	public record Area(int x, int y, int width, int height) {
	}

	/** A window that keeps track of its place, for the self-test to read. */
	public interface Tracked {
		/** The place and size the window last had while neither maximised nor full screen. */
		@Nullable Placement anchorkit$normal();
	}

	/** The placement last saved, or null when there is none or it cannot be read. */
	public static @Nullable Placement load() {
		Path file = file();
		if (!Files.exists(file)) {
			return null;
		}
		Properties properties = new Properties();
		try (Reader reader = Files.newBufferedReader(file, StandardCharsets.UTF_8)) {
			properties.load(reader);
			return new Placement(
				Integer.parseInt(properties.getProperty("x").trim()),
				Integer.parseInt(properties.getProperty("y").trim()),
				Integer.parseInt(properties.getProperty("width").trim()),
				Integer.parseInt(properties.getProperty("height").trim()),
				Boolean.parseBoolean(properties.getProperty("maximised", "false").trim()));
		} catch (IOException | RuntimeException e) {
			Kit.LOGGER.warn("[anchorkit] could not read {}: {}", file, e.toString());
			return null;
		}
	}

	/** Saves a placement for the next start. */
	public static void save(final Placement placement) {
		Path file = file();
		String text = "# where the game's window was left (Rust Anchor Kit); delete this file to open it at the game's own size\n"
			+ "x=" + placement.x() + "\n"
			+ "y=" + placement.y() + "\n"
			+ "width=" + placement.width() + "\n"
			+ "height=" + placement.height() + "\n"
			+ "maximised=" + placement.maximised() + "\n";
		try {
			Files.createDirectories(file.getParent());
			Files.writeString(file, text, StandardCharsets.UTF_8);
		} catch (IOException | RuntimeException e) {
			Kit.LOGGER.warn("[anchorkit] could not save {}: {}", file, e.toString());
		}
	}

	/** Forgets the saved placement. */
	public static void forget() {
		try {
			Files.deleteIfExists(file());
		} catch (IOException e) {
			Kit.LOGGER.warn("[anchorkit] could not delete {}: {}", file(), e.toString());
		}
	}

	/** The file the placement is kept in. */
	public static Path file() {
		return Kit.configDir().resolve(FILE);
	}

	/**
	 * A saved placement fitted to the screens there are now. On the screen that holds enough of its top edge, it keeps
	 * its place, shrunk to fit and pulled in so its title bar stays reachable; when no screen holds it, it comes back
	 * centred on the main screen.
	 */
	public static Placement fit(final Placement saved, final List<Area> areas, final Area main) {
		Area home = null;
		for (Area area : areas) {
			if (holds(area, saved)) {
				home = area;
				break;
			}
		}
		Area room = home != null ? home : main;
		int width = clamp(saved.width(), MIN_WIDTH, Math.max(MIN_WIDTH, room.width()));
		int height = clamp(saved.height(), MIN_HEIGHT, Math.max(MIN_HEIGHT, room.height() - TITLE));
		if (home == null) {
			return new Placement(main.x() + (main.width() - width) / 2, main.y() + Math.max(TITLE, (main.height() - height) / 2), width,
				height, saved.maximised());
		}
		int x = clamp(saved.x(), home.x() - width + GRIP, home.x() + home.width() - GRIP);
		int y = clamp(saved.y(), home.y() + TITLE, Math.max(home.y() + TITLE, home.y() + home.height() - GRIP));
		return new Placement(x, y, width, height, saved.maximised());
	}

	/** Whether enough of a window's top edge lies on a screen for it to be taken hold of there. */
	static boolean holds(final Area area, final Placement placement) {
		int left = Math.max(area.x(), placement.x());
		int right = Math.min(area.x() + area.width(), placement.x() + placement.width());
		int top = placement.y() - TITLE;
		return right - left >= GRIP && top >= area.y() - TITLE && top < area.y() + area.height() - GRIP;
	}

	/** The usable area of every screen there is now. */
	public static List<Area> areas() {
		List<Area> areas = new ArrayList<>();
		IntBuffer displays = SDLVideo.SDL_GetDisplays();
		if (displays == null) {
			return areas;
		}
		for (int i = displays.position(); i < displays.limit(); i++) {
			Area area = area(displays.get(i));
			if (area != null) {
				areas.add(area);
			}
		}
		return areas;
	}

	/** The usable area of the main screen, or null when it cannot be read. */
	public static @Nullable Area main() {
		return area(SDLVideo.SDL_GetPrimaryDisplay());
	}

	private static @Nullable Area area(final int display) {
		if (display == 0) {
			return null;
		}
		try (MemoryStack stack = MemoryStack.stackPush()) {
			SDL_Rect rect = SDL_Rect.malloc(stack);
			if (!SDLVideo.SDL_GetDisplayUsableBounds(display, rect) || rect.w() <= 0 || rect.h() <= 0) {
				return null;
			}
			return new Area(rect.x(), rect.y(), rect.w(), rect.h());
		}
	}

	private static int clamp(final int value, final int low, final int high) {
		return Math.max(low, Math.min(high, value));
	}
}
