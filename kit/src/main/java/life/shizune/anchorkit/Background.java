package life.shizune.anchorkit;

import com.mojang.blaze3d.platform.Window;
import net.minecraft.client.Minecraft;
import net.minecraft.sounds.SoundSource;
import org.jspecify.annotations.Nullable;

/**
 * The game in the background. While the window is shown but another one has the focus, the game draws at most
 * {@link #FRAMES} frames a second and every sound plays at {@link #VOLUME} of its volume; once the window has the focus
 * again both come back. A minimised window is the game's own to slow down, as it already does. Dynamic FPS does all of
 * this itself where it is installed (the gilded edition carries it), so there the kit stands down.
 */
public final class Background {
	/** The most frames a second drawn in the background. */
	public static final int FRAMES = 30;
	/** The share of each sound's volume played in the background. */
	public static final float VOLUME = 0.35F;

	/** Whether the window had the focus at the last tick; null before the first. */
	private static @Nullable Boolean focused;
	/** Whether Dynamic FPS is in the game, once looked for. */
	private static @Nullable Boolean dynamicFps;

	private Background() {
	}

	/** Whether the kit slows the game down in the background: switched on, and no Dynamic FPS. */
	public static boolean active() {
		if (dynamicFps == null) {
			dynamicFps = Background.class.getClassLoader().getResource("assets/dynamic_fps/textures/icon.png") != null
				|| Background.class.getClassLoader().getResource("dynamic_fps.mixins.json") != null;
			if (dynamicFps) {
				Kit.LOGGER.info("[anchorkit] Dynamic FPS is here: the game in the background is left to it");
			}
		}
		return !dynamicFps && Kit.get().quietBackground();
	}

	/** Whether the window is shown but has not the focus. */
	public static boolean behind(final Window window) {
		return !window.isFocused() && !window.isIconified();
	}

	/** The frame limit for the background: the game's own, at most {@link #FRAMES}. */
	public static int limit(final Window window, final int own) {
		return behind(window) && active() ? Math.min(own, FRAMES) : own;
	}

	/** A client tick: turns the sound down when the focus leaves the window, and back up when it returns. */
	public static void tick(final Minecraft minecraft) {
		boolean now = minecraft.getWindow().isFocused();
		if (focused != null && focused == now) {
			return;
		}
		boolean first = focused == null;
		focused = now;
		if (first && now) {
			return;
		}
		float gain = now || !active() ? 1.0F : VOLUME;
		try {
			for (SoundSource source : SoundSource.values()) {
				minecraft.getSoundManager().updateCategoryVolume(source, gain);
			}
		} catch (RuntimeException | LinkageError e) {
			Kit.LOGGER.warn("[anchorkit] the sound could not be turned {}: {}", now ? "back up" : "down", e.toString());
		}
	}
}
