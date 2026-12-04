package life.shizune.anchorkit.mixin;

import life.shizune.anchorkit.Kit;
import net.minecraft.client.gui.screens.worldselection.WorldOpenFlows;
import net.minecraft.world.level.storage.LevelStorageSource;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/**
 * A world with experimental settings opens without asking for a backup each time: the launcher backs every world up
 * before each start, and turns this off when the player turns its backups off. A world from an old customised preset
 * still asks, as the game would.
 */
@Mixin(WorldOpenFlows.class)
public abstract class WorldOpenFlowsMixin {
	@Inject(method = "askForBackup", at = @At("HEAD"), cancellable = true)
	private void anchorkit$noAsking(final LevelStorageSource.LevelStorageAccess levelAccess, final boolean oldCustomized,
		final Runnable proceedCallback, final Runnable cancelCallback, final CallbackInfo ci) {
		if (!oldCustomized && Kit.get().skipExperimentalWarning()) {
			Kit.LOGGER.info("[anchorkit] a world with experimental settings opens without asking: the launcher backed it up");
			ci.cancel();
			proceedCallback.run();
		}
	}
}
