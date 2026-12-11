package life.shizune.anchorkit.selftest;

import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import com.mojang.blaze3d.platform.Window;
import java.io.File;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Properties;
import life.shizune.anchorkit.Background;
import life.shizune.anchorkit.Kit;
import life.shizune.anchorkit.Loading;
import life.shizune.anchorkit.ShotNames;
import life.shizune.anchorkit.WorldMemory;
import life.shizune.anchorkit.WorldNames;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.components.toasts.SystemToast;
import net.minecraft.client.gui.components.toasts.ToastManager;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.worldselection.WorldOpenFlows;
import net.minecraft.client.quickplay.QuickPlay;
import net.minecraft.network.chat.Component;
import net.minecraft.world.level.storage.LevelStorageSource;

/**
 * The fixes added after the first kit, checked in the game: the loading report, the background frame limit, the quiet
 * notices, the experimental world that opens without asking, the screenshot names, the world record and the input
 * method kept to text boxes.
 */
final class Added {
	private Added() {
	}

	static void check(final Minecraft minecraft) throws ReflectiveOperationException, java.io.IOException {
		SelfTest.check(Loading.isReady(), "the launcher was told the game is ready once the loading screen went");
		SelfTest.check(Files.readString(Kit.configDir().resolve("anchorkit.properties"), StandardCharsets.UTF_8).contains("world_memory=true"),
			"the settings file says what the added fixes do");
		Properties started = new Properties();
		started.setProperty("quiet_background", "false");
		String added = Kit.missing("quiet_background=false\n", started);
		SelfTest.check(added.contains("instant_language=true") && added.contains("Rust Anchor Kit") && !added.contains("quiet_background"),
			"a settings file the launcher started gets the rest written in, its own switches left as they are");
		background(minecraft);
		notices(minecraft);
		experimental(minecraft);
		shots(minecraft);
		worlds();
		names(minecraft);
		InputMethodCheck.check(minecraft);
	}

	private static void names(final Minecraft minecraft) throws ReflectiveOperationException {
		String written = WorldNames.PREFIX + "e6ada3e99da2e4baa4e98b922028313129";
		SelfTest.check("正面交鋒 (11)".equals(WorldNames.decode(written)), "a world name the launcher wrote in hexadecimal is read back");
		SelfTest.check("New World".equals(WorldNames.decode("New World")) && WorldNames.decode(null) == null
			&& (WorldNames.PREFIX + "zz").equals(WorldNames.decode(WorldNames.PREFIX + "zz")), "any other name is left as it came");
		Method join = QuickPlay.class.getDeclaredMethod("joinSingleplayerWorld", Minecraft.class, String.class);
		SelfTest.check(Modifier.isStatic(join.getModifiers()), "the game still opens a named world by one static call");
		// the game is asked for a world that is not there, named the launcher's way: it says so on a screen of its own,
		// and by then the kit has read the name back
		Screen before = minecraft.gui.screen();
		join.setAccessible(true);
		join.invoke(null, minecraft, WorldNames.PREFIX + "e4b88de59ca8e98099e8a3a1");
		SelfTest.check("不在這裡".equals(WorldNames.last()), "the game opens a named world through the kit, which read back: " + WorldNames.last());
		minecraft.gui.setScreen(before);
	}

	private static void background(final Minecraft minecraft) {
		Window window = minecraft.getWindow();
		SelfTest.check(Background.active(), "the kit minds the background: no Dynamic FPS in this run");
		SelfTest.check(Background.limit(window, 240) == (Background.behind(window) ? Background.FRAMES : 240),
			"the frame limit is the game's own in front and at most " + Background.FRAMES + " behind");
		if (Background.behind(window)) {
			int limit = minecraft.getFramerateLimitTracker().getFramerateLimit();
			SelfTest.check(limit <= Background.FRAMES, "the game behind another window draws at most " + Background.FRAMES + " frames: " + limit);
		} else {
			SelfTest.line("skipped: the frame limit behind another window, the window having the focus");
		}
	}

	private static void notices(final Minecraft minecraft) {
		ToastManager toasts = minecraft.gui.toastManager();
		Component text = Component.literal("anchorkit self-test");
		SystemToast.add(toasts, SystemToast.SystemToastId.UNSECURE_SERVER_WARNING, text, text);
		SystemToast.add(toasts, SystemToast.SystemToastId.PERIODIC_NOTIFICATION, text, text);
		SystemToast.addOrUpdate(toasts, SystemToast.SystemToastId.UNSECURE_SERVER_WARNING, text, text);
		SelfTest.check(toasts.getToast(SystemToast.class, SystemToast.SystemToastId.UNSECURE_SERVER_WARNING) == null,
			"no notice that chat cannot be verified");
		SelfTest.check(toasts.getToast(SystemToast.class, SystemToast.SystemToastId.PERIODIC_NOTIFICATION) != null,
			"every other notice still shows");
		toasts.clear();
	}

	private static void experimental(final Minecraft minecraft) throws ReflectiveOperationException {
		boolean[] opened = new boolean[1];
		Method ask = WorldOpenFlows.class.getDeclaredMethod("askForBackup", LevelStorageSource.LevelStorageAccess.class, boolean.class,
			Runnable.class, Runnable.class);
		ask.setAccessible(true);
		Screen before = minecraft.gui.screen();
		ask.invoke(minecraft.createWorldOpenFlows(), null, false, (Runnable) () -> opened[0] = true, (Runnable) () -> { });
		SelfTest.check(opened[0] && minecraft.gui.screen() == before, "a world with experimental settings opens without asking for a backup");
	}

	private static void shots(final Minecraft minecraft) {
		File dir = new File(minecraft.gameDirectory, "screenshots");
		SelfTest.check(ShotNames.file(dir) == null, "away from a world a screenshot keeps the game's own name");
		SelfTest.check(ShotNames.clean("  霧宿：追放  <第一個>  ").equals("霧宿：追放 第一個"), "a world name is made safe for a file name: "
			+ ShotNames.clean("  霧宿：追放  <第一個>  "));
		SelfTest.check(ShotNames.clean("a_b|c?.").equals("a b c"), "underscores and the letters Windows refuses become spaces: "
			+ ShotNames.clean("a_b|c?."));
		SelfTest.check(ShotNames.clean("x".repeat(60)).length() == 40, "a long name is cut to forty letters");
	}

	private static void worlds() throws ReflectiveOperationException, java.io.IOException {
		Path file = Kit.configDir().resolve(WorldMemory.FILE);
		Files.deleteIfExists(file);
		set("folder", "selftest-world");
		set("name", "自我測試的世界");
		set("since", System.currentTimeMillis() - 5000);
		WorldMemory.close();
		set("folder", null);
		JsonObject all = JsonParser.parseString(Files.readString(file, StandardCharsets.UTF_8)).getAsJsonObject();
		JsonObject world = all.getAsJsonObject("worlds").getAsJsonObject("selftest-world");
		SelfTest.check("selftest-world".equals(all.get("last").getAsString()), "the world left is the last one played");
		SelfTest.check("自我測試的世界".equals(world.get("name").getAsString()) && world.get("seconds").getAsLong() >= 4
			&& world.get("last_played").getAsLong() > 0, "its name, its time and when it was played are written down: " + world);
		Files.deleteIfExists(file);
	}

	private static void set(final String field, final Object value) throws ReflectiveOperationException {
		Field f = WorldMemory.class.getDeclaredField(field);
		f.setAccessible(true);
		f.set(null, value);
	}
}
