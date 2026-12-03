package life.shizune.anchorkit.mixin;

import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.llamalad7.mixinextras.injector.wrapoperation.WrapOperation;
import java.util.concurrent.CompletableFuture;
import life.shizune.anchorkit.Kit;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.options.LanguageSelectScreen;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;

/**
 * A new language swaps the text only. The game would reload every resource for it, behind the Mojang loading screen,
 * though only the translations change: the fonts follow the font options, not the language. Loading the translations
 * again is all the language's own reload does, and it refreshes the item search on its way out, as the full reload
 * would. If that fails for any reason, the game's own full reload runs instead.
 */
@Mixin(LanguageSelectScreen.class)
public abstract class LanguageSelectScreenMixin {
	@WrapOperation(method = "onDone", at = @At(value = "INVOKE",
		target = "Lnet/minecraft/client/Minecraft;reloadResourcePacks()Ljava/util/concurrent/CompletableFuture;"))
	private CompletableFuture<Void> anchorkit$swapTextOnly(final Minecraft minecraft, final Operation<CompletableFuture<Void>> original) {
		if (!Kit.get().instantLanguage()) {
			return original.call(minecraft);
		}
		try {
			minecraft.getLanguageManager().onResourceManagerReload(minecraft.getResourceManager());
			Kit.LOGGER.info("[anchorkit] language now {}, without a resource reload", minecraft.getLanguageManager().getSelected());
			return CompletableFuture.completedFuture(null);
		} catch (RuntimeException | LinkageError e) {
			Kit.LOGGER.warn("[anchorkit] the language could not be swapped alone ({}): reloading every resource as the game would", e.toString());
			return original.call(minecraft);
		}
	}
}
