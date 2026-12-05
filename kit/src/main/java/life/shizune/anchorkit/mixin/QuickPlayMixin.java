package life.shizune.anchorkit.mixin;

import life.shizune.anchorkit.Kit;
import life.shizune.anchorkit.WorldNames;
import net.minecraft.client.quickplay.QuickPlay;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.ModifyVariable;

/**
 * The world the launcher asked the game to open straight away, read back from how the launcher wrote it: see
 * {@link WorldNames}.
 */
@Mixin(QuickPlay.class)
public abstract class QuickPlayMixin {
	@ModifyVariable(method = "joinSingleplayerWorld", at = @At("HEAD"), argsOnly = true)
	private static String anchorkit$worldName(final String identifier) {
		String world = WorldNames.decode(identifier);
		if (world != null && !world.equals(identifier)) {
			Kit.LOGGER.info("[anchorkit] opening the world the launcher named: {}", world);
		}
		return world;
	}
}
