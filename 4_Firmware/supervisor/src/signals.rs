//! **The signals the supervisor sends** (`7_Docs/contrat-superviseur.md` § 7): SIGTERM and SIGKILL
//! to a child it has not reaped yet — its pid cannot have been reused.
//!
//! The loop sends through [`Signals`], a type parameter of `Supervisor`, never through the kernel
//! directly: a send the kernel refuses (EPERM, without CAP_KILL on a child of another uid) is not
//! made on a host without a privilege, so the tests substitute their own, which refuses on command
//! (README, « Tests »). The product's is [`Kernel`]. A type parameter, not a trait object: the call
//! is static, and the call graph sees it.

use std::io;

use rustix::process::{Pid, Signal, kill_process};

/// Sends a signal to a process; an error is the kernel's refusal, said by the loop.
pub trait Signals {
    /// Sends `signal` to `pid`.
    fn send(&mut self, pid: Pid, signal: Signal) -> io::Result<()>;
}

/// The kernel's `kill(2)`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Kernel;

impl Signals for Kernel {
    fn send(&mut self, pid: Pid, signal: Signal) -> io::Result<()> {
        kill_process(pid, signal).map_err(io::Error::from)
    }
}

/// The signal's name, as the journal writes it.
pub fn name(signal: Signal) -> &'static str {
    if signal == Signal::KILL {
        "SIGKILL"
    } else if signal == Signal::TERM {
        "SIGTERM"
    } else {
        "a signal"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The kernel's send reaches the child. Its refusal is not provoked here: on a host it takes
    /// another uid's process, which a test does not signal (it might be signalled for real).
    #[test]
    fn the_kernel_sends_to_a_child() {
        let mut child = std::process::Command::new("sleep")
            .arg("30")
            .spawn()
            .unwrap();
        Kernel.send(Pid::from_child(&child), Signal::KILL).unwrap();
        assert!(!child.wait().unwrap().success());
        assert_eq!(name(Signal::TERM), "SIGTERM");
        assert_eq!(name(Signal::KILL), "SIGKILL");
    }
}
