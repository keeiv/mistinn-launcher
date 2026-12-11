package life.shizune.anchorkit;

import com.mojang.logging.LogUtils;
import java.io.File;
import java.io.IOException;
import java.io.Reader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Properties;
import net.minecraft.client.Minecraft;
import org.jspecify.annotations.Nullable;
import org.slf4j.Logger;

/**
 * The kit's switches, read once from {@code config/anchorkit.properties} in the game's folder. A missing file is
 * written with every fix on and a line saying what each one does; a missing or unreadable switch counts as on. Each
 * fix asks here before it changes anything, so turning one off leaves the game exactly as it was.
 */
public final class Kit {
	/** The kit's log, under the game's own. */
	public static final Logger LOGGER = LogUtils.getLogger();
	/** The settings file, in the game's config folder. */
	private static final String FILE = "anchorkit.properties";
	/** What a new settings file says: a note, then each switch with a line on what it does. */
	private static final String DEFAULTS = """
		# Rust Anchor Kit, the Mistinn launcher's own fixes for the game. true turns a fix on, false leaves the game as it was.

		# switching languages swaps the text only, without reloading every resource (no Mojang loading screen)
		instant_language=true

		# the window opens where it was left last time, at the same size, maximised if it was
		remember_window=true

		# the launcher's world list hears which world was played last, when and for how long
		world_memory=true

		# a screenshot's file name says where it was taken: the world and the coordinates after the time
		screenshot_names=true

		# with the window in the background the game draws at most 30 frames a second and plays quieter
		# (stands down when Dynamic FPS is in the game, which does the same)
		quiet_background=true

		# no "chat messages can't be verified" notice each time a friend's room is joined
		quiet_prompts=true

		# a world with experimental settings opens without asking for a backup each time
		# (the launcher turns this on only while it backs the worlds up before every start)
		skip_experimental_warning=true

		# the launcher hears how far the game has loaded, and when it is ready
		report_loading=true

		# on Windows with OpenGL, an input method left on only takes the keys while a text box is in use (MC-311297)
		ime_only_in_text=true
		""";

	/** The switches, once read. */
	private static @Nullable Kit loaded;

	private final Properties properties;

	private Kit(final Properties properties) {
		this.properties = properties;
	}

	/** The switches, read from the settings file on first use. */
	public static synchronized Kit get() {
		if (loaded == null) {
			loaded = new Kit(read());
		}
		return loaded;
	}

	/** Whether a language change swaps only the text. */
	public boolean instantLanguage() {
		return on(this.properties, "instant_language");
	}

	/** Whether the window is put back where it was left. */
	public boolean rememberWindow() {
		return on(this.properties, "remember_window");
	}

	/** Whether the worlds played are recorded for the launcher. */
	public boolean worldMemory() {
		return on(this.properties, "world_memory");
	}

	/** Whether a screenshot is named after where it was taken. */
	public boolean screenshotNames() {
		return on(this.properties, "screenshot_names");
	}

	/** Whether the game draws less and plays quieter in the background. */
	public boolean quietBackground() {
		return on(this.properties, "quiet_background");
	}

	/** Whether the notice that chat cannot be verified is left out. */
	public boolean quietPrompts() {
		return on(this.properties, "quiet_prompts");
	}

	/** Whether a world with experimental settings opens without asking for a backup. */
	public boolean skipExperimentalWarning() {
		return on(this.properties, "skip_experimental_warning");
	}

	/** Whether the loading progress is written to the log for the launcher. */
	public boolean reportLoading() {
		return on(this.properties, "report_loading");
	}

	/** Whether an input method takes the keys only while a text box is in use. */
	public boolean imeOnlyInText() {
		return on(this.properties, "ime_only_in_text");
	}

	/** The game's config folder: in the game's own folder once the game knows it, else beside where it was started. */
	public static Path configDir() {
		Minecraft minecraft = Minecraft.getInstance();
		File base = minecraft != null && minecraft.gameDirectory != null ? minecraft.gameDirectory : new File(".");
		return base.toPath().resolve("config");
	}

	private static boolean on(final Properties properties, final String key) {
		return !"false".equalsIgnoreCase(properties.getProperty(key, "true").trim());
	}

	/** The parts of a new settings file that {@code text} lacks: the note, and each switch it does not set. */
	public static String missing(final String text, final Properties properties) {
		StringBuilder out = new StringBuilder();
		for (String block : DEFAULTS.split("\n\n")) {
			String key = null;
			for (String line : block.split("\n")) {
				if (!line.startsWith("#") && line.contains("=")) {
					key = line.substring(0, line.indexOf('=')).trim();
				}
			}
			boolean lacking = key == null ? !text.contains("Rust Anchor Kit") : !properties.containsKey(key);
			if (lacking && !block.isBlank()) {
				// a blank line before each part, as in a new file
				out.append('\n').append(block.strip()).append('\n');
			}
		}
		return out.toString();
	}

	private static Properties read() {
		Properties properties = new Properties();
		Path file = configDir().resolve(FILE);
		try {
			if (!Files.exists(file)) {
				Files.createDirectories(file.getParent());
				Files.writeString(file, DEFAULTS, StandardCharsets.UTF_8);
			}
			try (Reader reader = Files.newBufferedReader(file, StandardCharsets.UTF_8)) {
				properties.load(reader);
			}
			String missing = missing(Files.readString(file, StandardCharsets.UTF_8), properties);
			if (!missing.isEmpty()) {
				// a file from an earlier kit, or one the launcher started: what it lacks is written in, each saying what it does
				Files.writeString(file, Files.readString(file, StandardCharsets.UTF_8) + missing, StandardCharsets.UTF_8);
			}
		} catch (IOException | RuntimeException e) {
			// an unreadable file leaves every fix on, as a new one would
			LOGGER.warn("[anchorkit] could not read {}: {}", file, e.toString());
		}
		return properties;
	}
}
