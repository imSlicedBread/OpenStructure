pub use os_model::LengthDisplay;

#[cfg(test)]
mod tests {
    use super::LengthDisplay::*;
    #[test]
    fn display_lengths_round_once_reduce_and_carry() {
        for (inches, label) in [
            (11.98, "1'-0\""),
            (11.96, "0'-11 15/16\""),
            (-0.01, "0'-0\""),
            (-24.25, "-2'-0 1/4\""),
            (32.5, "2'-8 1/2\""),
            (14.875, "1'-2 7/8\""),
        ] {
            assert_eq!(FeetInches.length(inches * 0.0254), label);
        }
        assert_eq!(Metres.length(0.8255), "0.826 m");
        assert_eq!(Millimetres.length(0.825), "825 mm");
        assert_eq!(DecimalFeet.length(1.0668), "3.500 ft");
        assert_eq!(FeetInches.area(0.3048 * 0.3048), "1.00 ft²");
    }
}
