package life.shizune.anchorkit.selftest.mixin;

import life.shizune.anchorkit.selftest.SelfTest;
import net.minecraft.client.Minecraft;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Each client tick gives the self-test its turn. */
@Mixin(Minecraft.class)
public abstract class TickMixin {
	@Inject(method = "tick", at = @At("HEAD"))
	private void anchorkit$selfTest(final CallbackInfo ci) {
		SelfTest.tick((Minecraft) (Object) this);
	}
}
