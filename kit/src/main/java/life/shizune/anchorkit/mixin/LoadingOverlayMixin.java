package life.shizune.anchorkit.mixin;

import life.shizune.anchorkit.Loading;
import net.minecraft.client.gui.screens.LoadingOverlay;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** The loading screen tells the launcher how far it has got, and when it is done (see {@link Loading}). */
@Mixin(LoadingOverlay.class)
public abstract class LoadingOverlayMixin {
	@Shadow
	private float currentProgress;
	@Shadow
	private long fadeOutStart;

	@Inject(method = "extractRenderState", at = @At("TAIL"))
	private void anchorkit$progress(final CallbackInfo ci) {
		Loading.progress(this.currentProgress);
	}

	@Inject(method = "tick", at = @At("TAIL"))
	private void anchorkit$done(final CallbackInfo ci) {
		if (this.fadeOutStart != -1L) {
			Loading.done();
		}
	}
}
