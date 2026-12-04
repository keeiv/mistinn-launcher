package life.shizune.anchorkit.mixin;

import java.io.File;
import life.shizune.anchorkit.Kit;
import life.shizune.anchorkit.ShotNames;
import net.minecraft.client.Screenshot;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/** A screenshot is named after where it was taken (see {@link ShotNames}). */
@Mixin(Screenshot.class)
public abstract class ScreenshotMixin {
	@Inject(method = "getFile", at = @At("HEAD"), cancellable = true)
	private static void anchorkit$named(final File dir, final CallbackInfoReturnable<File> cir) {
		try {
			File named = ShotNames.file(dir);
			if (named != null) {
				cir.setReturnValue(named);
			}
		} catch (RuntimeException | LinkageError e) {
			Kit.LOGGER.warn("[anchorkit] the screenshot keeps the game's own name: {}", e.toString());
		}
	}
}
