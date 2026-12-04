package life.shizune.anchorkit.mixin;

import life.shizune.anchorkit.Background;
import life.shizune.anchorkit.WorldMemory;
import net.minecraft.client.Minecraft;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** The client's ticks and its closing, for the fixes that watch the game as it goes. */
@Mixin(Minecraft.class)
public abstract class ClientMixin {
	@Inject(method = "tick", at = @At("TAIL"))
	private void anchorkit$watch(final CallbackInfo ci) {
		Minecraft minecraft = (Minecraft) (Object) this;
		try {
			Background.tick(minecraft);
			WorldMemory.tick(minecraft);
		} catch (RuntimeException | LinkageError e) {
			// a fix that cannot watch the game leaves it as it was
		}
	}

	@Inject(method = "stop", at = @At("HEAD"))
	private void anchorkit$closing(final CallbackInfo ci) {
		try {
			WorldMemory.close();
		} catch (RuntimeException | LinkageError e) {
			// the last minute in the world goes unrecorded
		}
	}
}
