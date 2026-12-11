package life.shizune.anchorkit;

import org.lwjgl.sdl.SDLProperties;
import org.lwjgl.sdl.SDLVideo;
import org.lwjgl.system.JNI;
import org.lwjgl.system.Library;
import org.lwjgl.system.SharedLibrary;

/**
 * Keeps a Windows input method to text boxes (MC-311297). SDL keeps one input-method state for all its windows and
 * ties it to the first window that asks for text, and turns input methods off for a new window through that state.
 * With OpenGL the game opens a hidden window of its own before the real one, so SDL's state belongs to the hidden
 * window: the game window keeps the input context Windows gave it, and an input method left on gathers the keys a
 * player moves with into words. Here the game window's own context is let go of whenever text input stops and given
 * back whenever it starts, which is what SDL means to do; with Vulkan, where SDL gets it right, this changes nothing.
 * Off Windows, or with the switch off, nothing is done.
 */
public final class InputMethod {
	private static final boolean WINDOWS = System.getProperty("os.name", "").startsWith("Windows");

	/** The window whose context is held here, and that context while it is let go of. */
	private static long hwnd;
	private static long context;
	private static boolean broken;
	private static SharedLibrary imm;

	private InputMethod() {
	}

	/** Gives the game window its input context while text input is on, and takes it away while it is off. */
	public static synchronized void follow(final long window, final boolean textInput) {
		if (!WINDOWS || broken || window == 0L || !Kit.get().imeOnlyInText()) {
			return;
		}
		try {
			long handle = SDLProperties.SDL_GetPointerProperty(SDLVideo.SDL_GetWindowProperties(window), SDLVideo.SDL_PROP_WINDOW_WIN32_HWND_POINTER, 0L);
			if (handle == 0L) {
				return;
			}
			if (handle != hwnd) {
				// a new window: whatever was kept belonged to another
				hwnd = handle;
				context = 0L;
			}
			long associate = library().getFunctionAddress("ImmAssociateContext");
			if (textInput) {
				if (context != 0L) {
					JNI.invokePPP(handle, context, associate);
					context = 0L;
				}
			} else {
				long previous = JNI.invokePPP(handle, 0L, associate);
				if (previous != 0L) {
					context = previous;
				}
			}
		} catch (RuntimeException | LinkageError e) {
			// a Windows without input methods, or one that refuses: leave it to the game from here on
			broken = true;
			Kit.LOGGER.warn("[anchorkit] the input method could not be kept to text boxes: {}", e.toString());
		}
	}

	private static SharedLibrary library() {
		if (imm == null) {
			imm = Library.loadNative(InputMethod.class, "org.lwjgl", "imm32");
		}
		return imm;
	}
}
