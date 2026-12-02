/**
 * TrackingLease: opt-in watchdog on the tracking offsets of :SXRr# :SXRh# :SXRd#.
 * See MountTrackingLease.h; commands :SXRL (Command_SX.cpp) and :GXRL (Command_GX.cpp).
 *
 * SOURCE: issue-68 (tracking offset lease)  AUTHOR: engineer  DATE: 2026-10-19  STATUS: active
 */
#include "MainUnit.h"

TrackingLease trackingLease;

bool TrackingLease::arm(unsigned long timeoutMs, int cmdPort)
{
  if (timeoutMs < MIN_TIMEOUT_MS || timeoutMs > MAX_TIMEOUT_MS)
    return false;
  if (!armed)
  {
    // Rates in effect now, restored at expiry
    snapshotHA = mount.tracking.RequestedTrackingRateHA;
    snapshotDEC = mount.tracking.RequestedTrackingRateDEC;
    snapshotMode = mount.tracking.sideralMode;
    expired = false;
  }
  armed = true;
  armedPort = cmdPort;
  timeout = timeoutMs;
  lastRefresh = millis();
  return true;
}

void TrackingLease::disarm()
{
  armed = false;
}

void TrackingLease::refresh()
{
  if (armed)
    lastRefresh = millis();
}

void TrackingLease::cancel()
{
  armed = false;
}

void TrackingLease::update()
{
  if (!armed || millis() - lastRefresh < timeout)
    return;
  armed = false;
  expired = true;
  // Re-applied as :SXRr# / :SXRd# apply a rate; tracking on/off is left as it is.
  mount.tracking.RequestedTrackingRateHA = snapshotHA;
  mount.tracking.RequestedTrackingRateDEC = snapshotDEC;
  mount.tracking.sideralMode = snapshotMode;
  mount.computeTrackingRate(true);
}

unsigned long TrackingLease::remaining() const
{
  if (!armed)
    return 0;
  unsigned long elapsed = millis() - lastRefresh;
  return elapsed < timeout ? timeout - elapsed : 0;
}
