################################################################################
#
# ostserver
#
################################################################################
# SOURCE: cyclops — 4_Firmware/image/br2-external/package/ostserver/ostserver.mk
# AUTHOR: engineer
# DATE: 2026-10-15 (the product image: 2026-10-16, #101)
# STATUS: active
#
# OST (ostserver), from the tree ci/image-ostlite.sh makes: the commit of 5_App/ost/upstream.txt
# taken by 5_App/ost/source.sh, the series of 5_App/ost/upstream-patches/ applied by series.py in
# the order of index.txt. CYCLOPS_OST_SRC names that tree; Buildroot copies it (SITE_METHOD local:
# no download, no hash), so nothing of OST and no copy of a patch is in this repository — the
# licence of OST stays OST's — and what is built changes with index.txt.
#
# Built: ostserver, ost-worker (the host of a module's worker, the executable OST starts for each
# module), the libraries every module links (ostbasemodule, ostindimodule), OST's tools (osttools:
# fileio and what it calls, the guide logs; out of the core since the series' L11.8, loaded by the
# core at the first image and by a module's host before a module that calls them), the modules of
# BR2_PACKAGE_OSTSERVER_MODULES, the translations ostserver embeds, the web front's static files
# (OST's frontend_www target, no Node); and ostsolverhost, the solver's process, with StellarSolver,
# the one library it alone links (the series' L13.8, #615): a module's worker starts it at its
# first findStars() or solveField(), from the worker's own directory
# (QCoreApplication::applicationDirPath(), libs/indimodule.cpp), so it is installed beside
# ost-worker, in /usr/bin. Installed: those and nothing else — not OST's install rules, which would
# install every module, its headers, its systemd unit and its CPack material.
#
# OpenCV: the module focus measures the sharpness of a frame by its Laplacian (the static library
# ostimagequality, libs/imagequality.cpp, linked by focus and inspector: opencv_core,
# opencv_imgproc). The other modules that need OpenCV are not built.
#
# Zeroconf is off (OST_ZEROCONF, the lot L11): ostserver does not announce itself, and does not
# link avahi.
#
# OST's version scripts (generate-version.sh, cmake/WriteGitData.cmake, its CPack files) ask git
# about the source directory: here, that directory sits inside the cyclops checkout, and git would
# answer with cyclops's commit. GIT_DIR=/nonexistent makes them take their fallback ("unknown"); the
# commit of OST and the head of the series are in BUILD-INFO.txt and /etc/<record>/build.txt.

OSTSERVER_VERSION = series
OSTSERVER_SITE = $(CYCLOPS_OST_SRC)
OSTSERVER_SITE_METHOD = local
OSTSERVER_LICENSE = GPL-3.0
OSTSERVER_LICENSE_FILES = LICENSE
# openssl: OST's WebSocket server compiles its wss mode (--ssl) in, with Qt's SSL classes, which
# qt6base only builds with OpenSSL (the image runs it without --ssl: plain ws, as the front over
# http expects).
OSTSERVER_DEPENDENCIES = \
	cfitsio gsl host-qt6tools indi libnova opencv4 openssl \
	qt6base qt6scxml qt6websockets wcslib zlib

OSTSERVER_MODULES = $(call qstrip,$(BR2_PACKAGE_OSTSERVER_MODULES))

ifeq ($(BR2_PACKAGE_OSTSERVER),y)
ifeq ($(CYCLOPS_OST_SRC),)
$(error ostserver: CYCLOPS_OST_SRC is not set (ci/image-ostlite.sh makes the tree and exports it))
endif
endif

# lrelease from host-qt6tools (OST looks for it in the build machine's own Qt directories).
OSTSERVER_CONF_ENV = GIT_DIR=/nonexistent
OSTSERVER_CONF_OPTS = \
	-DQT_LRELEASE_EXECUTABLE=$(HOST_DIR)/bin/lrelease \
	-DOST_ZEROCONF=OFF

OSTSERVER_BUILD_ENV = GIT_DIR=/nonexistent

define OSTSERVER_BUILD_CMDS
	$(TARGET_MAKE_ENV) $(OSTSERVER_BUILD_ENV) $(BR2_CMAKE) --build $(OSTSERVER_BUILDDIR) \
		-j$(PARALLEL_JOBS) --target ostserver ost-worker ostsolverhost osttools \
		$(addprefix ost,$(OSTSERVER_MODULES)) frontend_www
endef

define OSTSERVER_INSTALL_TARGET_CMDS
	$(INSTALL) -D -m 0755 $(OSTSERVER_BUILDDIR)/ostserver $(TARGET_DIR)/usr/bin/ostserver
	$(INSTALL) -D -m 0755 $(OSTSERVER_BUILDDIR)/ost-worker $(TARGET_DIR)/usr/bin/ost-worker
	$(INSTALL) -D -m 0755 $(OSTSERVER_BUILDDIR)/ostsolverhost $(TARGET_DIR)/usr/bin/ostsolverhost
	$(foreach lib,ostbasemodule ostindimodule osttools $(addprefix ost,$(OSTSERVER_MODULES)),\
		$(INSTALL) -D -m 0755 $(OSTSERVER_BUILDDIR)/lib$(lib).so \
			$(TARGET_DIR)/usr/lib/lib$(lib).so$(sep))
	cp -a $(OSTSERVER_BUILDDIR)/libs/stellarsolver/libstellarsolver*.so* $(TARGET_DIR)/usr/lib/
	rm -rf $(TARGET_DIR)/var/www/ost
	mkdir -p $(TARGET_DIR)/var/www/ost
	cp -a $(OSTSERVER_BUILDDIR)/front-www/. $(TARGET_DIR)/var/www/ost/
endef

$(eval $(cmake-package))
