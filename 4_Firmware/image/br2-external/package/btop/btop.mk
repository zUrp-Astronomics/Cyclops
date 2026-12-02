################################################################################
#
# btop
#
################################################################################
# SOURCE: cyclops — 4_Firmware/image/br2-external/package/btop/btop.mk
# AUTHOR: engineer
# DATE: 2026-10-16 (the product image: 2026-10-16, #101)
# STATUS: active
#
# btop 1.4.7, the process monitor of the console and ssh (the product image). Buildroot
# master's package/btop/btop.mk at commit dbdf7d35cd0a504afa0b8e26353f64be7a5236c2, unchanged
# below this header; Buildroot 2026.08 has no btop. Its version is pinned here, its source's
# SHA-256 in btop.hash. btop stops at start without a UTF-8 locale ("No UTF-8 locale detected!"):
# the images that carry it generate en_US.UTF-8 (BR2_GENERATE_LOCALE) and export LANG
# (board/zero2w-locale/overlay/etc/profile.d/locale.sh).

BTOP_VERSION = 1.4.7
BTOP_SITE = $(call github,aristocratos,btop,v$(BTOP_VERSION))
BTOP_LICENSE = Apache-2.0, MIT with exception (fmt)
BTOP_LICENSE_FILES = LICENSE include/fmt/LICENSE.rst

BTOP_SUPPORTS_IN_SOURCE_BUILD = NO

BTOP_CONF_OPTS = \
	-DBTOP_GPU=$(if $(BR2_PACKAGE_BTOP_GPU),ON,OFF) \
	-DBTOP_LTO=$(if $(BR2_ENABLE_LTO),ON,OFF) \
	-DBTOP_RSMI_STATIC=OFF \
	-DBTOP_STATIC=$(if $(BR2_STATIC_LIBS),ON,OFF)

ifeq ($(BR2_PACKAGE_BTOP_GPU),y)
BTOP_LICENSE += , MIT (intel_gpu_top)
BTOP_LICENSE_FILES += src/linux/intel_gpu_top/intel_gpu_top.c
endif

ifneq ($(BR2_TOOLCHAIN_HAS_SSP),y)
BTOP_CONF_OPTS += -DHAS_FSTACK_PROTECTOR=OFF
endif

$(eval $(cmake-package))
