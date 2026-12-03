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
	/** What a new settings file says. */
	private static final String DEFAULTS = """
		# Rust Anchor Kit, the Mistinn launcher's own fixes for the game. true turns a fix on, false leaves the game as it was.

		# switching languages swaps the text only, without reloading every resource (no Mojang loading screen)
		instant_language=true

		# the window opens where it was left last time, at the same size, maximised if it was
		remember_window=true
		""";

	/** The switches, once read. */
	private static @Nullable Kit loaded;

	private final boolean instantLanguage;
	private final boolean rememberWindow;

	private Kit(final Properties properties) {
		this.instantLanguage = on(properties, "instant_language");
		this.rememberWindow = on(properties, "remember_window");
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
		return this.instantLanguage;
	}

	/** Whether the window is put back where it was left. */
	public boolean rememberWindow() {
		return this.rememberWindow;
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
		} catch (IOException | RuntimeException e) {
			// an unreadable file leaves every fix on, as a new one would
			LOGGER.warn("[anchorkit] could not read {}: {}", file, e.toString());
		}
		return properties;
	}
}
