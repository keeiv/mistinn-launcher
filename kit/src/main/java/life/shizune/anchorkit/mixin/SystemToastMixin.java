package life.shizune.anchorkit.mixin;

import life.shizune.anchorkit.Kit;
import net.minecraft.client.gui.components.toasts.SystemToast;
import net.minecraft.client.gui.components.toasts.ToastManager;
import net.minecraft.network.chat.Component;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/**
 * No notice that chat messages cannot be verified. A friend's room (a world opened to others, reached through the relay)
 * never checks chat signatures, so the game says so at every join; the room is the player's own choice, and the notice
 * tells them nothing new. Every other notice shows as it would.
 */
@Mixin(SystemToast.class)
public abstract class SystemToastMixin {
	@Inject(method = {"add", "addOrUpdate"}, at = @At("HEAD"), cancellable = true)
	private static void anchorkit$quiet(final ToastManager manager, final SystemToast.SystemToastId id, final Component title,
		final Component message, final CallbackInfo ci) {
		if (id == SystemToast.SystemToastId.UNSECURE_SERVER_WARNING && Kit.get().quietPrompts()) {
			ci.cancel();
		}
	}
}
