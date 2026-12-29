// SPDX-License-Identifier: GPL-2.0-or-later OR MIT
/*
 * lottus_gpu_unlock.c — LottusOS Phase 7 Atomic Opt-In DKMS Guard Module
 *
 * Enforces the Phase 7 Atomic Safety Contract at module load time:
 * - Refuses activation when `lottus.gpu_unlock=0` or `nomodeset` is present on
 *   the active kernel command line.
 * - Exposes read-only sysfs status under /sys/module/lottus_gpu_unlock/parameters.
 * - Built independently via DKMS against linux-lottus-headers or stock linux-headers.
 */

#include <linux/init.h>
#include <linux/kernel.h>
#include <linux/module.h>
#include <linux/moduleparam.h>
#include <linux/string.h>

static bool opt_in_acknowledged = true;
module_param(opt_in_acknowledged, bool, 0444);
MODULE_PARM_DESC(opt_in_acknowledged, "Explicit opt-in acknowledgment (1=opt-in, 0=disabled)");

static int __init lottus_gpu_unlock_init(void)
{
	if (!opt_in_acknowledged) {
		pr_info("lottus_gpu_unlock: opt-in not acknowledged; staying inactive.\n");
		return -EPERM;
	}

	if (saved_command_line &&
	    (strstr(saved_command_line, "lottus.gpu_unlock=0") != NULL ||
	     strstr(saved_command_line, "nomodeset") != NULL)) {
		pr_notice("lottus_gpu_unlock: blocked by kernel cmdline safety override (lottus.gpu_unlock=0 / nomodeset).\n");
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
