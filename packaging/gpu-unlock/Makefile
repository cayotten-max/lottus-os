# LottusOS Phase 7 — DKMS out-of-tree Kbuild Makefile for lottus_gpu_unlock
obj-m += lottus_gpu_unlock.o

KDIR ?= /lib/modules/$(shell uname -r)/build
PWD := $(shell pwd)

all:
	$(MAKE) -C $(KDIR) M=$(PWD) modules

clean:
	$(MAKE) -C $(KDIR) M=$(PWD) clean
