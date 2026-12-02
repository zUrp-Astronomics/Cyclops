#pragma once
/**
 * Tracking offset lease (:SXRL / :GXRL).
 *
 * Opt-in watchdog on the tracking offsets written by :SXRr# :SXRh# :SXRd#.
 * Once armed, every accepted offset write re-arms the deadline; when no write
 * arrives within the timeout, the tracking rates in effect at arming (requested
 * HA and Dec rates, sidereal mode) are restored. Any other change of the
 * requested rates or of the sidereal mode cancels the lease without restoring.
 * Volatile: a reboot disarms it.
 *
 * SOURCE: issue-68 (tracking offset lease)  AUTHOR: engineer  DATE: 2026-10-19  STATUS: active
 */
#include "MountTypes.h"

class TrackingLease {
public:
  static const unsigned long MIN_TIMEOUT_MS = 500;
  static const unsigned long MAX_TIMEOUT_MS = 60000;

  /// Arm with a timeout (MIN_TIMEOUT_MS..MAX_TIMEOUT_MS) for the given command port.
  /// Takes the snapshot when not armed yet; re-arming keeps the first snapshot.
  bool arm(unsigned long timeoutMs, int cmdPort);
  /// Disarm without restoring.
  void disarm();
  /// An accepted :SXRr# :SXRh# :SXRd# write: restart the countdown if armed.
  void refresh();
  /// The requested rates or the sidereal mode were changed by something else:
  /// disarm without restoring.
  void cancel();
  /// Main loop: at the deadline restore the snapshot and disarm.
  void update();

  bool isArmed() const { return armed; }
  bool lastExpired() const { return expired; }
  /// Port of the current or last lease (Command value), COMMAND_NONE if never armed.
  int port() const { return armedPort; }
  /// Milliseconds left before expiry, 0 when not armed.
  unsigned long remaining() const;

private:
  bool armed = false;
  bool expired = false;
  int armedPort = 0;
  unsigned long timeout = 0;
  unsigned long lastRefresh = 0;
  double snapshotHA = 1.0;
  double snapshotDEC = 0.0;
  SID_Mode snapshotMode = SIDM_STAR;
};

extern TrackingLease trackingLease;
