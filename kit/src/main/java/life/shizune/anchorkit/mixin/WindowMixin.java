package life.shizune.anchorkit.mixin;

import com.mojang.blaze3d.platform.Window;
import life.shizune.anchorkit.Kit;
import life.shizune.anchorkit.WindowMemory;
import org.jspecify.annotations.Nullable;
import org.lwjgl.sdl.SDLVideo;
import org.spongepowered.asm.mixin.Final;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.Unique;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/**
 * The window opens where it was left. Just before the new window takes its mode, the saved place and size (fitted to
 * the screens there are now) become its windowed place and size, so the game's own windowed mode puts it there, and a
 * game that starts full screen comes out of it there. A window left maximised is maximised again once it is up. While
 * the game runs, the place and size the window has when neither maximised nor full screen are kept; when the window
 * closes they are saved, with whether it was maximised. A hidden window (a test run) saves nothing.
 */
@Mixin(Window.class)
public abstract class WindowMixin implements WindowMemory.Tracked {
	@Shadow
	@Final
	private long handle;
	@Shadow
	private int windowedX;
	@Shadow
	private int windowedY;
	@Shadow
	private int windowedWidth;
	@Shadow
	private int windowedHeight;
	@Shadow
	private boolean fullscreenRequested;
	@Shadow
	private int x;
	@Shadow
	private int y;
	@Shadow
	private int width;
	@Shadow
	private int height;

	/** The window's last place and size while neither maximised nor full screen. */
	@Unique
	private WindowMemory.@Nullable Placement anchorkit$normal;
	/** Whether the window was left maximised and is to be maximised again once it is up. */
	@Unique
	private boolean anchorkit$maximise;

	@Shadow
	private boolean isWindowFullscreen() {
		throw new AssertionError("shadowed");
	}

	@Inject(method = "<init>(Lcom/mojang/blaze3d/platform/WindowEventHandler;Lcom/mojang/blaze3d/platform/DisplayData;Ljava/lang/String;"
		+ "ZLjava/lang/String;Lcom/mojang/blaze3d/platform/MonitorManager;Lcom/mojang/renderpearl/api/device/GpuBackend;I)V",
		at = @At(value = "INVOKE", target = "Lcom/mojang/blaze3d/platform/Window;setMode()V"))
	private void anchorkit$placeAsLeft(final CallbackInfo ci) {
		if (!Kit.get().rememberWindow()) {
			return;
		}
		try {
			WindowMemory.Placement saved = WindowMemory.load();
			WindowMemory.Area main = WindowMemory.main();
			if (saved == null || main == null) {
				return;
			}
			WindowMemory.Placement fitted = WindowMemory.fit(saved, WindowMemory.areas(), main);
			this.windowedX = fitted.x();
			this.windowedY = fitted.y();
			this.windowedWidth = fitted.width();
			this.windowedHeight = fitted.height();
			// a game starting full screen takes these as the place to come back to
			this.x = fitted.x();
			this.y = fitted.y();
			this.width = fitted.width();
			this.height = fitted.height();
			this.anchorkit$maximise = fitted.maximised();
		} catch (RuntimeException | LinkageError e) {
			Kit.LOGGER.warn("[anchorkit] the window could not be put back where it was: {}", e.toString());
		}
	}

	@Inject(method = "<init>(Lcom/mojang/blaze3d/platform/WindowEventHandler;Lcom/mojang/blaze3d/platform/DisplayData;Ljava/lang/String;"
		+ "ZLjava/lang/String;Lcom/mojang/blaze3d/platform/MonitorManager;Lcom/mojang/renderpearl/api/device/GpuBackend;I)V",
		at = @At("TAIL"))
	private void anchorkit$upAsLeft(final CallbackInfo ci) {
		this.anchorkit$normal = new WindowMemory.Placement(this.windowedX, this.windowedY, this.windowedWidth, this.windowedHeight, false);
		if (!this.anchorkit$maximise || this.fullscreenRequested) {
			return;
		}
		try {
			// a hidden window (a test run) is never maximised: that would show it
			if ((SDLVideo.SDL_GetWindowFlags(this.handle) & SDLVideo.SDL_WINDOW_HIDDEN) == 0) {
				SDLVideo.SDL_MaximizeWindow(this.handle);
			}
		} catch (RuntimeException | LinkageError e) {
			Kit.LOGGER.warn("[anchorkit] the window could not be maximised again: {}", e.toString());
		}
	}

	@Inject(method = {"onMove", "onResize"}, at = @At("TAIL"))
	private void anchorkit$keepNormal(final int first, final int second, final CallbackInfo ci) {
		try {
			long flags = SDLVideo.SDL_GetWindowFlags(this.handle);
			long away = SDLVideo.SDL_WINDOW_MAXIMIZED | SDLVideo.SDL_WINDOW_MINIMIZED | SDLVideo.SDL_WINDOW_FULLSCREEN;
			if ((flags & away) == 0 && !this.isWindowFullscreen()) {
				this.anchorkit$normal = new WindowMemory.Placement(this.x, this.y, this.width, this.height, false);
			}
		} catch (RuntimeException | LinkageError e) {
			// the place is only remembered; the game goes on as it was
		}
	}

	@Inject(method = "close", at = @At("HEAD"))
	private void anchorkit$rememberPlace(final CallbackInfo ci) {
		WindowMemory.Placement normal = this.anchorkit$normal;
		if (normal == null || !Kit.get().rememberWindow()) {
			return;
		}
		try {
			long flags = SDLVideo.SDL_GetWindowFlags(this.handle);
			if ((flags & SDLVideo.SDL_WINDOW_HIDDEN) != 0) {
				return;
			}
			boolean maximised = (flags & SDLVideo.SDL_WINDOW_MAXIMIZED) != 0;
			WindowMemory.save(new WindowMemory.Placement(normal.x(), normal.y(), normal.width(), normal.height(), maximised));
		} catch (RuntimeException | LinkageError e) {
			Kit.LOGGER.warn("[anchorkit] the window's place could not be saved: {}", e.toString());
		}
	}

	@Override
	public WindowMemory.@Nullable Placement anchorkit$normal() {
		return this.anchorkit$normal;
	}
}
