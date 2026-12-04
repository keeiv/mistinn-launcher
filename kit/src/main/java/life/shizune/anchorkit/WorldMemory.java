package life.shizune.anchorkit;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import net.minecraft.client.Minecraft;
import net.minecraft.client.server.IntegratedServer;
import net.minecraft.world.level.storage.LevelResource;
import org.jspecify.annotations.Nullable;

/**
 * The worlds played, for the launcher's world list. While a world of this game's own is open, its folder, its name and
 * the time spent in it are kept in {@code config/anchorkit-worlds.json}: every minute, and when the world is left. The
 * launcher reads the file to say which world was played last, when, and for how long, and to start the game straight
 * into it. A world joined on someone else's server is not recorded.
 */
public final class WorldMemory {
	/** The file the worlds are kept in, in the game's config folder. */
	public static final String FILE = "anchorkit-worlds.json";
	/** How often the time in the open world is written down, in ticks. */
	private static final int EVERY = 20 * 60;
	private static final Gson GSON = new GsonBuilder().setPrettyPrinting().disableHtmlEscaping().create();

	/** The folder of the world open now, or null. */
	private static @Nullable String folder;
	/** The open world's name. */
	private static String name = "";
	/** When the time in the open world was last counted, in milliseconds. */
	private static long since;
	private static int ticks;

	private WorldMemory() {
	}

	/** A client tick: notices a world opened or left, and writes the time down now and then. */
	public static void tick(final Minecraft minecraft) {
		if (!Kit.get().worldMemory()) {
			return;
		}
		String now = null;
		String title = "";
		IntegratedServer server = minecraft.getSingleplayerServer();
		if (server != null && minecraft.level != null) {
			try {
				Path root = server.getWorldPath(LevelResource.ROOT).toAbsolutePath().normalize();
				now = root.getFileName() == null ? null : root.getFileName().toString();
				title = server.getWorldData().getLevelName();
			} catch (RuntimeException | LinkageError e) {
				now = null;
			}
		}
		if (now == null ? folder != null : !now.equals(folder)) {
			if (folder != null) {
				write();
			}
			folder = now;
			name = title;
			since = System.currentTimeMillis();
			ticks = 0;
			if (folder != null) {
				write();
			}
			return;
		}
		if (folder != null && ++ticks >= EVERY) {
			ticks = 0;
			write();
		}
	}

	/** The game is closing: the time in a world still open is written down. */
	public static void close() {
		if (folder != null && Kit.get().worldMemory()) {
			write();
		}
	}

	/** Adds the time since it was last counted to the open world, marks it the last one played and saves the file. */
	private static void write() {
		String id = folder;
		if (id == null) {
			return;
		}
		long millis = System.currentTimeMillis();
		long seconds = Math.max(0, (millis - since) / 1000);
		since += seconds * 1000;
		Path file = Kit.configDir().resolve(FILE);
		try {
			JsonObject all = read(file);
			JsonObject worlds = all.has("worlds") && all.get("worlds").isJsonObject() ? all.getAsJsonObject("worlds") : new JsonObject();
			JsonObject world = worlds.has(id) && worlds.get(id).isJsonObject() ? worlds.getAsJsonObject(id) : new JsonObject();
			long before = world.has("seconds") ? world.get("seconds").getAsLong() : 0;
			world.addProperty("name", name);
			world.addProperty("last_played", millis / 1000);
			world.addProperty("seconds", before + seconds);
			worlds.add(id, world);
			all.addProperty("last", id);
			all.add("worlds", worlds);
			Files.createDirectories(file.getParent());
			// written beside it and moved into place, so the launcher never reads half a file
			Path partial = file.resolveSibling(FILE + ".part");
			Files.writeString(partial, GSON.toJson(all), StandardCharsets.UTF_8);
			Files.move(partial, file, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
		} catch (IOException | RuntimeException e) {
			Kit.LOGGER.warn("[anchorkit] the world played could not be written down: {}", e.toString());
		}
	}

	/** The file as it stands, or an empty record when it is missing or unreadable. */
	private static JsonObject read(final Path file) {
		try {
			if (Files.exists(file)) {
				return JsonParser.parseString(Files.readString(file, StandardCharsets.UTF_8)).getAsJsonObject();
			}
		} catch (IOException | RuntimeException e) {
			Kit.LOGGER.warn("[anchorkit] {} could not be read, starting it anew: {}", FILE, e.toString());
		}
		return new JsonObject();
	}
}
