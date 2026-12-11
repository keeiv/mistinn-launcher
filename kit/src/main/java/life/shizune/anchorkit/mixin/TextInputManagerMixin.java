package life.shizune.anchorkit.mixin;

import com.mojang.blaze3d.platform.TextInputManager;
import com.mojang.blaze3d.platform.Window;
import life.shizune.anchorkit.InputMethod;
import org.spongepowered.asm.mixin.Final;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/**
 * Tells {@link InputMethod} whenever the game turns text input on or off, and once when the game starts with it off,
 * so the input method follows the text boxes (MC-311297).
 */
@Mixin(TextInputManager.class)
public abstract class TextInputManagerMixin {
	@Shadow
	@Final
	private Window window;
	@Shadow
	private boolean textInputEnabled;

	@Inject(method = "<init>", at = @At("TAIL"))
	private void anchorkit$startWithout(final Window window, final CallbackInfo ci) {
		InputMethod.follow(window.handle(), false);
	}

	@Inject(method = "startTextInput(Ljava/lang/Object;)V", at = @At("TAIL"))
	private void anchorkit$afterStart(final Object owner, final CallbackInfo ci) {
		InputMethod.follow(this.window.handle(), this.textInputEnabled);
	}

	@Inject(method = "stopTextInput()V", at = @At("TAIL"))
	private void anchorkit$afterStop(final CallbackInfo ci) {
		InputMethod.follow(this.window.handle(), this.textInputEnabled);
	}
}
