// SOURCE: cyclops — 4_Firmware/liaison/src/config.rs, the liaison's parameters
// AUTHOR: engineer
// DATE: 2026-10-17 (the stop line and the relay: 2026-10-17, #147; the rate offset's lease and freshness: 2026-10-18, #163; the clock's tolerance, proposition 2's agreement only: 2026-10-23, #310)
// STATUS: active

//! The liaison's parameters. Those noted `‹…›` are the parameters of the degradation
//! (`7_Docs/degradation-sync-teenastro.md` § 3.2), at their starting values: the measures on a
//! board fix them ([carte 1]). They are the UART's, not laws of the liaison: a board reached by
//! another byte stream (a pseudo-terminal, a socket, a board under Linux one day) changes them
//! here, nothing else (the workshop's architecture note, last paragraph).

use std::time::Duration;

use cyclops_messages::outbox::Limits;

/// Everything the liaison's timing and bounds depend on.
#[derive(Clone, Debug)]
pub struct Config {
    /// `‹silence›`: time without a byte before each frame (D1).
    pub silence: Duration,
    /// `‹délai(c)›` of a command; for a reply ended by `#`, it starts again at each byte (D3).
    pub delay: Duration,
    /// `‹délai(:GXAS#)›`.
    pub delay_gxas: Duration,
    /// `‹délai max›`: the wait after the lone `#` of the opening (D5, step 1), the longest of the
    /// `‹délai(c)›` — the 2 s of `:A<n>#` and `:AW#`, which the liaison does not send yet.
    pub delay_max: Duration,
    /// `‹N échecs›`: failed exchanges in a row before the session is lost.
    pub failures: u32,
    /// `‹période de reprise›`: between two openings, and between two re-readings of a broken
    /// hypothesis.
    pub retry: Duration,
    /// Between two readings of `:GXAS#` when no operation asks for the line.
    pub poll: Duration,
    /// Between two publications of the state, with or without change.
    pub publish: Duration,
    /// Between two heartbeats to the supervisor.
    pub heartbeat: Duration,
    /// The longest the main loop waits without serving its socket and its clocks: the
    /// granularity of every wait on the line.
    pub service: Duration,
    /// A main loop that did not turn for longer has been frozen (degradation S34).
    pub freeze: Duration,
    /// The longest D1 drains a line that never falls silent before giving up on the exchange.
    pub max_drain: Duration,
    /// How far the board's time and the system's may be apart for an established origin to stay
    /// established — kept under `/run` across a restart of the liaison, or kept across a loss of
    /// the session within one run (proposition 2; `time.rs`). The board gives whole seconds
    /// (CT § 5.3). The system's clock is only read: chrony sets it.
    pub clock_tolerance: Duration,
    /// Events kept for the subscribers that come back.
    pub events_kept: usize,
    /// Requests that may wait for the line.
    pub queue: usize,
    /// The ceiling of the socket's clients connected at once (`--max-clients`): one more is
    /// answered a `goodbye` (`over_limit`) and closed (`7_Docs/contrat-socket-liaison.md` § 2).
    pub max_clients: usize,
    /// The bounds of a client's outbox.
    pub outbox: Limits,
    /// `‹délai freinage›`: the wait of the guiding read back at 0 after a `:Q<d>#` of the lane's
    /// stop line (CT § 13.1).
    pub brake: Duration,
    /// `‹N arrêts›`: the `:Q<d>#` sent for one move before the `:Q#` (CT § 13.1).
    pub stops: u32,
    /// Frames of the hand controller in the liaison's queue, at most, whatever their connection:
    /// beyond, the relay stops reading its connection until they are served.
    pub relay_pending: usize,
    /// `‹bail décalage›`: a rate offset of Cyclops not posed again for this long is cancelled by
    /// the liaison (CT § 6.4, step 4) [architect, 2026-10-17, E11-1; carte 22].
    pub lease: Duration,
    /// `‹fraîcheur›`: the oldest reading a cancellation of the rate offset takes its owner from;
    /// an older one is read again first (CT § 6.4, « Annuler », step 1).
    pub freshness: Duration,
    /// `‹relecture mise en service›`: between two re-readings of the microsteps, when the line is
    /// free — another client on the USB port leaves no trace of `:SXMM` that `:GXAS#` always shows
    /// (`7_Docs/contrat-mise-en-service.md` § 3.3).
    pub commissioning: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            silence: Duration::from_millis(10),
            delay: Duration::from_millis(30),
            delay_gxas: Duration::from_millis(80),
            delay_max: Duration::from_secs(2),
            failures: 3,
            retry: Duration::from_secs(1),
            poll: Duration::from_millis(250),
            publish: Duration::from_millis(250),
            heartbeat: Duration::from_secs(1),
            service: Duration::from_millis(5),
            freeze: Duration::from_millis(500),
            max_drain: Duration::from_millis(500),
            clock_tolerance: Duration::from_secs(1),
            events_kept: 256,
            queue: 32,
            max_clients: 16,
            outbox: Limits::default(),
            brake: Duration::from_secs(2),
            stops: 2,
            relay_pending: 8,
            lease: Duration::from_secs(5),
            freshness: Duration::from_millis(150),
            commissioning: Duration::from_secs(10),
        }
    }
}
