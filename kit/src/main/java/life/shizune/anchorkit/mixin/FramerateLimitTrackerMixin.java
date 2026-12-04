package life.shizune.anchorkit.mixin;

import com.mojang.blaze3d.platform.FramerateLimitTracker;
import life.shizune.anchorkit.Background;
import net.minecraft.client.Minecraft;
import org.spongepowered.asm.mixin.Final;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/** With the window behind another, the game draws no more than {@link Background#FRAMES} frames a second. */
@Mixin(FramerateLimitTracker.class)
public abstract class FramerateLimitTrackerMixin {
	@Shadow
	@Final
	private Minecraft minecraft;

	@Inject(method = "getFramerateLimit", at = @At("RETURN"), cancellable = true)
	private void anchorkit$background(final CallbackInfoReturnable<Integer> cir) {
		try {
			int own = cir.getReturnValueI();
			int limit = Background.limit(this.minecraft.getWindow(), own);
			if (limit != own) {
				cir.setReturnValue(limit);
			}
		} catch (RuntimeException | LinkageError e) {
			// the game's own limit stands
		}
	}
}
