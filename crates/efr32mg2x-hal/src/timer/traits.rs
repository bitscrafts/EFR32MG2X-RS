//! timer: the place where a PWM duty-cycle contract will be implemented, and the reason nothing is here yet.
//!
//! ## What this file is for
//!
//! This file is reserved for the `embedded-hal` implementations of `timer`. It holds none today, and it is kept so that the
//! day a standard contract exists, the implementation has an obvious home and a caller finds it where every other module
//! keeps its own.
//!
//! ## Why the error type is what it is
//!
//! There is no error type here, because there is no implementation to give one to. `embedded-hal` 1.0 has `SetDutyCycle`, but the driver expresses duty as a percentage of the programmed top, and a trait that took a raw `u16` against a different scale would be a quiet disagreement.
//!
//! ## What the implementation does not do
//!
//! It does not exist, and the module does not pretend otherwise: a caller that needs a PWM duty-cycle contract uses the driver's own methods
//! in the parent module, which are the supported way. `pwm` builds the duty arithmetic on this timer, and that is where a duty is set today.

// Placeholder for future embedded-hal PWM trait implementations
// When embedded-hal v1.0 PWM traits stabilize, implementations will be added here

// Example structure for future PWM trait:
//
// impl embedded_hal::pwm::SetDutyCycle for Timer0 {
//     fn max_duty_cycle(&self) -> u16 {
//         self.get_top_value() as u16
//     }
//
//     fn set_duty_cycle(&mut self, duty: u16) -> Result<(), Self::Error> {
//         let duty_percent = (duty as u64 * 100 / self.get_top_value() as u64) as u8;
//         self.set_duty_cycle(PwmChannel::Channel0, duty_percent)
//     }
// }
