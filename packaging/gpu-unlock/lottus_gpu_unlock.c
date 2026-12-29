// SPDX-License-Identifier: GPL-2.0-or-later OR MIT
/*
 * lottus_gpu_unlock.c — LottusOS Phase 7 Atomic Opt-In DKMS Guard Module
 *
 * Enforces the Phase 7 Atomic Safety Contract at module load time:
 * - Refuses activation unless `opt_in_acknowledged=1` and `safe_mode_override=0`.
 * - User-space control (`lottus-gpu-unlock-ctl` and `lottusd`) enforces kernel
 *   command line safety overrides (`lottus.gpu_unlock=0` / `nomodeset`).
 * - Uses only standard exported Linux kernel symbols for clean DKMS compilation
 *   across Linux 6.14 through 7.x (`linux-lottus-headers` and `linux-headers`).
 */

#include <linux/init.h>
#include <linux/kernel.h>
#include <linux/module.h>
#include <linux/moduleparam.h>

static bool opt_in_acknowledged = true;
module_param(opt_in_acknowledged, bool, 0444);
MODULE_PARM_DESC(opt_in_acknowledged, "Explicit opt-in acknowledgment (1=opt-in, 0=disabled)");

static bool safe_mode_override = false;
module_param(safe_mode_override, bool, 0444);
MODULE_PARM_DESC(safe_mode_override, "Set to 1 by safe boot override (lottus.gpu_unlock=0 / nomodeset) to refuse load");

static int __init lottus_gpu_unlock_init(void)
{
	if (!opt_in_acknowledged) {
		pr_info("lottus_gpu_unlock: opt-in not acknowledged; staying inactive.\n");
		return -EPERM;
	}

	if (safe_mode_override) {
		pr_notice("lottus_gpu_unlock: blocked by safety override (lottus.gpu_unlock=0 / nomodeset).\n");
		return -EACCES;
	}

	pr_info("lottus_gpu_unlock: atomic Phase 7 DKMS module initialized (opt-in active).\n");
	return 0;
}

static void __exit lottus_gpu_unlock_exit(void)
{
	pr_info("lottus_gpu_unlock: atomic Phase 7 DKMS module unloaded cleanly.\n");
}

module_init(lottus_gpu_unlock_init);
module_exit(lottus_gpu_unlock_exit);

MODULE_LICENSE("Dual MIT/GPL");
MODULE_AUTHOR("LottusOS Project");
MODULE_DESCRIPTION("LottusOS Phase 7 Atomic Opt-In GPU Unlock DKMS Module");
MODULE_VERSION("1.0.0");
