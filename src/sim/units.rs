//! Constants and number formatting.

pub const BOLTZMANN: f64 = 1.380_649e-23;
pub const AVOGADRO: f64 = 6.022_140_76e23;
pub const GAS_CONSTANT: f64 = 8.314_462_618;
pub const ATOMIC_MASS_UNIT: f64 = 1.660_539_066_60e-27;
pub const MICROMETRE: f64 = 1e-6;
pub const NANOMETRE: f64 = 1e-9;
pub const ANGSTROM: f64 = 1e-10;

pub fn kelvin(celsius: f64) -> f64 {
    celsius + 273.15
}

/// Viscosity of water, Pa·s (Vogel-type fit, within a few percent from 0 to 100 °C).
pub fn water_viscosity(celsius: f64) -> f64 {
    2.414e-5 * 10f64.powf(247.8 / (kelvin(celsius) - 140.0))
}

/// "1.25 ps", "30.00 s" …: a time with the SI prefix that suits it.
pub fn fmt_time(seconds: f64) -> String {
    let a = seconds.abs();
    let (scale, unit) = match a {
        _ if a == 0.0 || a >= 1.0 => (1.0, "s"),
        _ if a < 1e-12 => (1e15, "fs"),
        _ if a < 1e-9 => (1e12, "ps"),
        _ if a < 1e-6 => (1e9, "ns"),
        _ if a < 1e-3 => (1e6, "µs"),
        _ => (1e3, "ms"),
    };
    format!("{:.2} {unit}", seconds * scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn water_viscosity_matches_handbook() {
        assert!((water_viscosity(20.0) - 1.002e-3).abs() < 3e-5);
        assert!((water_viscosity(37.0) - 0.692e-3).abs() < 3e-5);
    }

    #[test]
    fn times_get_a_fitting_prefix() {
        assert_eq!(fmt_time(1.25e-12), "1.25 ps");
        assert_eq!(fmt_time(0.0), "0.00 s");
        assert_eq!(fmt_time(30.0), "30.00 s");
    }
}
