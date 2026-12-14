//! Project display preference. Persistent geometry is always expressed in metres.
use crate::Project;
use os_core::{Result, ensure};

const KEY: &str = "org.openstructure.project.length-display.v1";
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LengthDisplay {
    #[default]
    Metres,
    Millimetres,
    DecimalFeet,
    FeetInches,
}

impl LengthDisplay {
    pub fn length(self, metres: f64) -> String {
        if !metres.is_finite() {
            return "—".into();
        }
        match self {
            Self::Metres => format!("{metres:.3} m"),
            Self::Millimetres => format!("{:.0} mm", metres * 1000.),
            Self::DecimalFeet => format!("{:.3} ft", metres / 0.3048),
            Self::FeetInches => {
                // Round only once, before splitting, so 11 31/32" carries into a foot.
                let ticks = (metres.abs() * 16. / 0.0254).round();
                if ticks > (1u64 << 53) as f64 {
                    return format!("{metres:e} m");
                }
                let ticks = ticks as u64;
                let sign = if metres < 0. && ticks != 0 { "-" } else { "" };
                let feet = ticks / 192;
                let inches = ticks / 16 % 12;
                let fraction = ticks % 16;
                if fraction == 0 {
                    return format!("{sign}{feet}'-{inches}\"");
                }
                let divisor = 1 << fraction.trailing_zeros();
                format!(
                    "{sign}{feet}'-{inches} {}/{}\"",
                    fraction / divisor,
                    16 / divisor
                )
            }
        }
    }
    pub fn pair(self, width: f64, height: f64) -> String {
        if self == Self::Metres {
            format!("{width:.3} × {height:.3} m")
        } else {
            format!("{} × {}", self.length(width), self.length(height))
        }
    }
    pub fn signed(self, value: f64) -> String {
        let text = self.length(value);
        if text.starts_with('-') {
            text
        } else {
            format!("+{text}")
        }
    }
    pub fn area_suffix(self) -> &'static str {
        match self {
            Self::Metres | Self::Millimetres => "m²",
            Self::DecimalFeet | Self::FeetInches => "ft²",
        }
    }

    pub fn area_number(self, square_metres: f64, precision: usize) -> String {
        let value = match self {
            Self::Metres | Self::Millimetres => square_metres,
            Self::DecimalFeet | Self::FeetInches => square_metres / 0.3048_f64.powi(2),
        };
        format!("{value:.precision$}")
    }

    pub fn area(self, square_metres: f64) -> String {
        format!(
            "{} {}",
            self.area_number(square_metres, 2),
            self.area_suffix()
        )
    }
}

impl Project {
    pub fn length_display(&self) -> LengthDisplay {
        self.known_display().unwrap_or_default()
    }

    fn known_display(&self) -> Option<LengthDisplay> {
        Some(match self.header.properties.get(KEY)?.as_str()? {
            "mm" => LengthDisplay::Millimetres,
            "ft" => LengthDisplay::DecimalFeet,
            "ft-in-16" => LengthDisplay::FeetInches,
            "m" => LengthDisplay::Metres,
            _ => return None,
        })
    }

    /// Keep unknown and newer metadata intact, including across a default reset.
    pub fn set_length_display(&mut self, units: LengthDisplay) -> Result<()> {
        ensure(
            !self.header.properties.contains_key(KEY) || self.known_display().is_some(),
            "Unsupported project length display. Existing property preserved.",
        )?;
        if self.length_display() == units {
            return Ok(());
        }
        let code = match units {
            LengthDisplay::Metres => {
                self.header.properties.remove(KEY);
                return Ok(());
            }
            LengthDisplay::Millimetres => "mm",
            LengthDisplay::DecimalFeet => "ft",
            LengthDisplay::FeetInches => "ft-in-16",
        };
        self.header.properties.insert(KEY.to_string(), code.into());
        Ok(())
    }
}
