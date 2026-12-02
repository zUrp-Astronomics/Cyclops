################################################################################
#
# wcslib
#
################################################################################
# SOURCE: cyclops — 4_Firmware/image/br2-external/package/wcslib/wcslib.mk
# AUTHOR: engineer
# DATE: 2026-10-15
# STATUS: active
#
# WCSLIB, absent from Buildroot 2026.08. 8.4 is the version Debian 13 ships. The C library only:
# no Fortran wrappers, no PGPLOT, no utilities; --disable-flex builds the parsers from the C files
# the release ships already generated, so that flex is not needed. Its GNU makefiles are not
# written for a parallel make.

WCSLIB_VERSION = 8.4
WCSLIB_SOURCE = wcslib-$(WCSLIB_VERSION).tar.bz2
WCSLIB_SITE = https://www.atnf.csiro.au/computing/software/wcs/wcslib-releases
WCSLIB_LICENSE = LGPL-3.0+
WCSLIB_LICENSE_FILES = COPYING COPYING.LESSER
WCSLIB_INSTALL_STAGING = YES
WCSLIB_MAKE = $(MAKE1)
WCSLIB_CONF_OPTS = \
	--disable-fortran \
	--without-pgplot \
	--without-cfitsio \
	--disable-utils \
	--disable-flex

$(eval $(autotools-package))
