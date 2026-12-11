package life.shizune.anchorkit.selftest;

import net.minecraft.client.Minecraft;
import org.lwjgl.sdl.SDLProperties;
import org.lwjgl.sdl.SDLVideo;
import org.lwjgl.system.JNI;
import org.lwjgl.system.Library;
import org.lwjgl.system.SharedLibrary;

/**
 * The input method in play (MC-311297), asked of Windows itself: the game window must hold no input context while no
 * text box has the keys, so an input method left on cannot gather the keys a player moves with into a word, and must
 * hold one while a box has them. The run uses OpenGL, where the fault lives: that backend opens a hidden window of its
 * own first, and SDL's input-method handling stays with that window. Off Windows there is nothing to ask.
 */
final class InputMethodCheck {
	private InputMethodCheck() {
	}

	static void check(final Minecraft minecraft) {
		if (!System.getProperty("os.name", "").startsWith("Windows")) {
			SelfTest.line("ok: the input method check is for Windows only, skipped here");
			return;
		}
		long window = minecraft.getWindow().handle();
		long hwnd = SDLProperties.SDL_GetPointerProperty(SDLVideo.SDL_GetWindowProperties(window), SDLVideo.SDL_PROP_WINDOW_WIN32_HWND_POINTER, 0L);
		SelfTest.check(hwnd != 0L, "the game window's Windows handle is known");
		if (hwnd == 0L) {
			return;
		}
		SelfTest.check(!held(hwnd), "with no text box in use, the game window holds no input method (MC-311297)");
		Object owner = new Object();
		minecraft.textInputManager().startTextInput(owner);
		SelfTest.check(held(hwnd), "a text box in use gives the window its input method");
		minecraft.textInputManager().stopTextInput(owner);
		SelfTest.check(!held(hwnd), "and the input method goes again when the box lets go");
	}

	/** Whether the window holds an input context, as Windows reports it. */
	private static boolean held(final long hwnd) {
		try (SharedLibrary imm = Library.loadNative(InputMethodCheck.class, "org.lwjgl", "imm32")) {
			long context = JNI.invokePP(hwnd, imm.getFunctionAddress("ImmGetContext"));
			if (context != 0L) {
				JNI.invokePPI(hwnd, context, imm.getFunctionAddress("ImmReleaseContext"));
			}
			return context != 0L;
		}
	}
}
