################################################################################
#
# cfitsio
#
################################################################################
# SOURCE: cyclops — 4_Firmware/image/br2-external/package/cfitsio/cfitsio.mk
# AUTHOR: engineer
# DATE: 2026-10-15
# STATUS: active
#
# CFITSIO, absent from Buildroot 2026.08. 4.6.2 is the version Debian 13 ships. Reentrant, as INDI
# and StellarSolver use it from several threads; no remote file access (curl), no Fortran
# wrappers: nothing in the image reads a FITS file over the network or from Fortran.

CFITSIO_VERSION = 4.6.2
CFITSIO_SITE = https://heasarc.gsfc.nasa.gov/FTP/software/fitsio/c
CFITSIO_LICENSE = CFITSIO (MIT-like, NASA)
CFITSIO_LICENSE_FILES = licenses/License.txt
CFITSIO_INSTALL_STAGING = YES
CFITSIO_DEPENDENCIES = zlib
CFITSIO_CONF_OPTS = \
	--enable-reentrant \
	--disable-curl \
	--without-fortran \
	--without-bzip2

$(eval $(autotools-package))
