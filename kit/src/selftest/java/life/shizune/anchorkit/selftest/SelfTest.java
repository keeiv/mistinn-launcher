package life.shizune.anchorkit.selftest;

import com.mojang.blaze3d.platform.Window;
import java.io.IOException;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.List;
import life.shizune.anchorkit.Kit;
import life.shizune.anchorkit.WindowMemory;
import life.shizune.anchorkit.WindowMemory.Area;
import life.shizune.anchorkit.WindowMemory.Placement;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.components.ObjectSelectionList;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.options.LanguageSelectScreen;
import net.minecraft.locale.Language;
import org.jspecify.annotations.Nullable;
import org.lwjgl.sdl.SDLVideo;

/**
 * The kit's fixes, checked in the game. Once the game has settled on a screen (the 霧宿 title, when the mod is in the
 * run), a language is chosen through the game's own language screen and the first one chosen back; neither may bring
 * the loading screen, and the game's and the 霧宿 mod's text must follow. The window must have opened where the run's
 * saved place put it, fitted to the screens there are (where there is a screen at all: a CI runner draws off screen);
 * places are fitted on made-up screens; a saved place must read back as it was. The fixes added since are checked in
 * {@link Added}. Each check is logged, the verdict ("anchorkit selftest: ok" or "anchorkit selftest: FAILED") is the
 * last line of {@code anchorkit-selftest.txt} in the game folder, and the game closes.
 */
public final class SelfTest {
	/** The file the verdict is written to, in the game folder. */
	private static final String RESULT = "anchorkit-selftest.txt";
	/** Ticks a screen must stay up before the checks start. */
	private static final int SETTLED = 40;
	/** Ticks to wait for the game to settle before giving up: five minutes. */
	private static final int PATIENCE = 20 * 60 * 5;

	private static final List<String> LINES = new ArrayList<>();
	private static int ticks;
	private static int steady;
	private static @Nullable Screen seen;
	private static boolean done;
	private static boolean failed;

	private SelfTest() {
	}

	/** A client tick: waits for a settled screen, then runs every check once and closes the game. */
	public static void tick(final Minecraft minecraft) {
		if (done) {
			return;
		}
		ticks++;
		Screen screen = minecraft.gui.screen();
		if (minecraft.gui.overlay() != null || screen == null) {
			steady = 0;
			seen = null;
		} else if (screen == seen) {
			steady++;
		} else {
			seen = screen;
			steady = 0;
		}
		if (ticks > PATIENCE) {
			fail("the game never settled on a screen");
			finish(minecraft);
			return;
		}
		if (steady < SETTLED || screen == null) {
			return;
		}
		try {
			line("started on " + screen.getClass().getName());
			switches();
			language(minecraft, screen);
			window(minecraft);
			Added.check(minecraft);
		} catch (Throwable t) {
			fail("the self-test itself broke: " + t);
			Kit.LOGGER.error("[anchorkit selftest] broke", t);
		}
		finish(minecraft);
	}

	private static void switches() {
		Kit kit = Kit.get();
		check(kit.instantLanguage() && kit.rememberWindow() && kit.worldMemory() && kit.screenshotNames() && kit.quietBackground()
			&& kit.quietPrompts() && kit.skipExperimentalWarning() && kit.reportLoading() && kit.imeOnlyInText(), "every fix is on by default");
		check(Files.exists(Kit.configDir().resolve("anchorkit.properties")), "the settings file is written, saying what each fix does");
	}

	private static void language(final Minecraft minecraft, final Screen home) throws ReflectiveOperationException {
		String first = minecraft.getLanguageManager().getSelected();
		String other = first.startsWith("ja") ? "en_us" : "ja_jp";
		boolean mistinn = Language.getInstance().has("gui.mistinn.map.here");
		String before = mistinn ? text("gui.mistinn.map.here") : "";
		String firstName = text("language.name");
		line("languages: from " + first + " to " + other + (mistinn ? ", with the 霧宿 mod" : ", without the 霧宿 mod"));

		choose(minecraft, home, other);
		check(minecraft.gui.overlay() == null, "a new language brings no loading screen");
		check(other.equals(minecraft.getLanguageManager().getSelected()) && other.equals(minecraft.options.languageCode),
			"the game takes the new language: " + minecraft.getLanguageManager().getSelected());
		String otherName = minecraft.getLanguageManager().getLanguage(other).name();
		check(otherName.equals(text("language.name")), "the game's own text is in it: " + text("language.name"));
		if (mistinn) {
			check(!before.equals(text("gui.mistinn.map.here")), "the 霧宿 mod's text is in it: " + text("gui.mistinn.map.here"));
		}
		check(minecraft.gui.screen() == home, "the screen the language was chosen from comes back");

		choose(minecraft, home, first);
		check(minecraft.gui.overlay() == null, "going back brings no loading screen either");
		check(firstName.equals(text("language.name")), "the first language is back: " + text("language.name"));
		if (mistinn) {
			check(before.equals(text("gui.mistinn.map.here")), "and the 霧宿 mod's text with it: " + text("gui.mistinn.map.here"));
		}
	}

	/** Opens the game's own language screen over {@code home}, picks a language in its list and presses Done. */
	@SuppressWarnings({"unchecked", "rawtypes"})
	private static void choose(final Minecraft minecraft, final Screen home, final String code) throws ReflectiveOperationException {
		LanguageSelectScreen screen = new LanguageSelectScreen(home, minecraft.options, minecraft.getLanguageManager());
		minecraft.gui.setScreen(screen);
		Field listField = LanguageSelectScreen.class.getDeclaredField("languageSelectionList");
		listField.setAccessible(true);
		ObjectSelectionList list = (ObjectSelectionList) listField.get(screen);
		ObjectSelectionList.Entry pick = null;
		for (Object entry : list.children()) {
			Field codeField = entry.getClass().getDeclaredField("code");
			codeField.setAccessible(true);
			if (code.equals(codeField.get(entry))) {
				pick = (ObjectSelectionList.Entry) entry;
				break;
			}
		}
		if (pick == null) {
			throw new IllegalStateException("the language list has no " + code);
		}
		list.setSelected(pick);
		Method done = LanguageSelectScreen.class.getDeclaredMethod("onDone");
		done.setAccessible(true);
		done.invoke(screen);
	}

	private static void window(final Minecraft minecraft) {
		Window window = minecraft.getWindow();
		Placement normal = (Object) window instanceof WindowMemory.Tracked tracked ? tracked.anchorkit$normal() : null;
		check(normal != null, "the window keeps track of its place");
		if (normal == null) {
			return;
		}
		Placement preset = WindowMemory.load();
		Area main = WindowMemory.main();
		check(preset != null && main != null, "the run starts with a place to put the window back to, and a screen to fit it to");
		String driver = SDLVideo.SDL_GetCurrentVideoDriver();
		if ("offscreen".equals(driver) || "dummy".equals(driver)) {
			// a machine with no screen (a CI runner) puts its windows wherever it likes
			line("skipped: where the window opened, on a machine with no screen (" + driver + ")");
		} else if (preset != null && main != null) {
			Placement expected = WindowMemory.fit(preset, WindowMemory.areas(), main);
			check(normal.width() == expected.width() && normal.height() == expected.height()
				&& Math.abs(normal.x() - expected.x()) <= 2 && Math.abs(normal.y() - expected.y()) <= 2,
				"the window opened where it was left: " + normal + " for " + expected);
		}

		Area left = new Area(0, 0, 1920, 1040);
		Area right = new Area(1920, 0, 1280, 984);
		List<Area> both = List.of(left, right);
		Placement kept = new Placement(200, 150, 1280, 720, false);
		check(WindowMemory.fit(kept, both, left).equals(kept), "a window on a screen stays where it was");
		Placement aside = new Placement(2100, 100, 1000, 700, true);
		check(WindowMemory.fit(aside, both, left).equals(aside), "a window on the second screen stays there, maximised as it was");
		Placement lost = WindowMemory.fit(new Placement(2100, 100, 1000, 700, false), List.of(left), left);
		check(lost.equals(new Placement(460, 170, 1000, 700, false)), "a window left on a screen since unplugged comes back centred on the main one: " + lost);
		Placement big = WindowMemory.fit(new Placement(0, 40, 4000, 3000, false), List.of(left), left);
		check(big.equals(new Placement(0, 40, 1920, 1040 - WindowMemory.TITLE, false)), "a window larger than its screen shrinks to it: " + big);
		Placement high = WindowMemory.fit(new Placement(300, 5, 800, 600, false), List.of(left), left);
		check(high.y() == WindowMemory.TITLE, "a window whose title bar is off the top comes down to show it: " + high);
		Placement small = WindowMemory.fit(new Placement(100, 100, 50, 50, false), List.of(left), left);
		check(small.width() == WindowMemory.MIN_WIDTH && small.height() == WindowMemory.MIN_HEIGHT, "a window too small grows to the game's smallest: " + small);

		Placement saved = new Placement(123, 145, 1011, 622, true);
		WindowMemory.save(saved);
		check(saved.equals(WindowMemory.load()), "a saved place reads back as it was");
		WindowMemory.forget();
		check(WindowMemory.load() == null, "and is gone once forgotten");
	}

	/** A line of the language now in use, as written, its placeholders left in. */
	private static String text(final String key) {
		return Language.getInstance().getOrDefault(key);
	}

	static void check(final boolean condition, final String what) {
		if (condition) {
			line("ok: " + what);
		} else {
			fail(what);
		}
	}

	private static void fail(final String what) {
		failed = true;
		line("FAILED: " + what);
	}

	static void line(final String text) {
		LINES.add(text);
		Kit.LOGGER.info("[anchorkit selftest] {}", text);
	}

	private static void finish(final Minecraft minecraft) {
		done = true;
		line(failed ? "anchorkit selftest: FAILED" : "anchorkit selftest: ok");
		try {
			Files.write(minecraft.gameDirectory.toPath().resolve(RESULT), LINES, StandardCharsets.UTF_8);
		} catch (IOException e) {
			Kit.LOGGER.error("[anchorkit selftest] could not write {}", RESULT, e);
		}
		minecraft.stop();
	}
}
