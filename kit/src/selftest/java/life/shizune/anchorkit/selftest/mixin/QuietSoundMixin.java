package life.shizune.anchorkit.selftest.mixin;

import net.minecraft.client.sounds.SoundEngine;
import org.lwjgl.openal.AL10;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** The self-test runs silent: each time the sound engine starts, the listener's gain goes to zero. */
@Mixin(SoundEngine.class)
public abstract class QuietSoundMixin {
	@Inject(method = "loadLibrary", at = @At("TAIL"))
	private void anchorkit$silent(final CallbackInfo ci) {
		try {
			AL10.alListenerf(AL10.AL_GAIN, 0.0F);
		} catch (RuntimeException | UnsatisfiedLinkError ignored) {
			// no sound device: silent already
		}
	}
}
