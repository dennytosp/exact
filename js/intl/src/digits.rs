//! ECMA-402 digit options: which digits of a number to keep, and how many zeros to add.

use crate::catalogue::NumberPattern;
use crate::{NumberNotation, NumberOptions, NumberStyle};
use fixed_decimal::{Decimal, FloatPrecision, SignedRoundingMode, UnsignedRoundingMode};
use icu_decimal::CompactDecimalFormatter;

/// ECMA-402 SetNumberFormatDigitOptions, `roundingMode`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RoundingMode {
    Ceil,
    Floor,
    Expand,
    Trunc,
    HalfCeil,
    HalfFloor,
    #[default]
    HalfExpand,
    HalfTrunc,
    HalfEven,
}

impl RoundingMode {
    const NAMES: [(&'static str, Self); 9] = [
        ("ceil", Self::Ceil),
        ("floor", Self::Floor),
        ("expand", Self::Expand),
        ("trunc", Self::Trunc),
        ("halfCeil", Self::HalfCeil),
        ("halfFloor", Self::HalfFloor),
        ("halfExpand", Self::HalfExpand),
        ("halfTrunc", Self::HalfTrunc),
        ("halfEven", Self::HalfEven),
    ];

    pub fn from_name(name: &str) -> Option<Self> {
        Self::NAMES
            .into_iter()
            .find_map(|(s, mode)| (s == name).then_some(mode))
    }

    pub fn name(self) -> &'static str {
        Self::NAMES
            .into_iter()
            .find_map(|(s, mode)| (mode == self).then_some(s))
            .expect("every rounding mode has an ECMA-402 name")
    }

    fn signed(self) -> SignedRoundingMode {
        match self {
            Self::Ceil => SignedRoundingMode::Ceil,
            Self::Floor => SignedRoundingMode::Floor,
            Self::Expand => SignedRoundingMode::Unsigned(UnsignedRoundingMode::Expand),
            Self::Trunc => SignedRoundingMode::Unsigned(UnsignedRoundingMode::Trunc),
            Self::HalfCeil => SignedRoundingMode::HalfCeil,
            Self::HalfFloor => SignedRoundingMode::HalfFloor,
            Self::HalfExpand => SignedRoundingMode::Unsigned(UnsignedRoundingMode::HalfExpand),
            Self::HalfTrunc => SignedRoundingMode::Unsigned(UnsignedRoundingMode::HalfTrunc),
            Self::HalfEven => SignedRoundingMode::Unsigned(UnsignedRoundingMode::HalfEven),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TrailingZeroDisplay {
    #[default]
    Auto,
    StripIfInteger,
}

/// ECMA-402 SetNumberFormatDigitOptions, `roundingPriority`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RoundingPriority {
    /// Significant digits replace fraction digits.
    #[default]
    Auto,
    MorePrecision,
    LessPrecision,
}

/// ECMA-402 `signDisplay`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SignDisplay {
    #[default]
    Auto,
    Never,
    Always,
    ExceptZero,
    Negative,
}

impl SignDisplay {
    const NAMES: [(&'static str, Self); 5] = [
        ("auto", Self::Auto),
        ("never", Self::Never),
        ("always", Self::Always),
        ("exceptZero", Self::ExceptZero),
        ("negative", Self::Negative),
    ];

    pub fn from_name(name: &str) -> Option<Self> {
        Self::NAMES
            .into_iter()
            .find_map(|(s, display)| (s == name).then_some(display))
    }

    pub fn name(self) -> &'static str {
        Self::NAMES[self as usize].0
    }
}

impl From<SignDisplay> for fixed_decimal::SignDisplay {
    fn from(display: SignDisplay) -> Self {
        match display {
            SignDisplay::Auto => Self::Auto,
            SignDisplay::Never => Self::Never,
            SignDisplay::Always => Self::Always,
            SignDisplay::ExceptZero => Self::ExceptZero,
            SignDisplay::Negative => Self::Negative,
        }
    }
}

/// The minimum and maximum digits of each kind that limits a number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DigitLimits {
    fraction: Option<(u8, u8)>,
    significant: Option<(u8, u8)>,
    priority: RoundingPriority,
}

impl DigitLimits {
    pub(crate) fn new(options: &NumberOptions, currency_digits: Option<u8>) -> Self {
        let NumberOptions {
            min_fraction_digits: min,
            max_fraction_digits: max,
            min_significant_digits: min_significant,
            max_significant_digits: max_significant,
            rounding_priority: priority,
            ..
        } = *options;
        let has_significant = min_significant.or(max_significant).is_some();
        let compact = options.notation != NumberNotation::Standard;
        let has_fraction = min.or(max).is_some();
        if priority == RoundingPriority::Auto && compact && !has_significant && !has_fraction {
            // Compact defaults keep the more precise of two significant digits and a
            // whole significand.
            return Self {
                fraction: Some((0, 0)),
                significant: Some((1, 2)),
                priority: RoundingPriority::MorePrecision,
            };
        }
        let both = priority != RoundingPriority::Auto;
        let (default_min, default_max) = match (options.notation, currency_digits) {
            (NumberNotation::Standard, Some(digits)) => (digits, digits),
            _ if options.style == NumberStyle::Percent => (0, 0),
            _ => (0, 3),
        };
        let max = max.unwrap_or(default_max.max(min.unwrap_or(0)));
        let fraction = (min.unwrap_or(default_min.min(max)), max);
        let significant = (min_significant.unwrap_or(1), max_significant.unwrap_or(21));
        Self {
            fraction: (both || !has_significant).then_some(fraction),
            significant: (both || has_significant).then_some(significant),
            priority,
        }
    }

    pub(crate) fn store(self, options: &mut NumberOptions) {
        options.min_fraction_digits = self.fraction.map(|(min, _)| min);
        options.max_fraction_digits = self.fraction.map(|(_, max)| max);
        options.min_significant_digits = self.significant.map(|(min, _)| min);
        options.max_significant_digits = self.significant.map(|(_, max)| max);
        options.rounding_priority = self.priority;
    }

    /// Choose between the positions of the last digit that each limit keeps. A tie goes
    /// to significant digits for more precision and to fraction digits for less.
    fn prefers_significant(self, fraction: i16, significant: i16) -> bool {
        match (self.fraction, self.significant) {
            (Some(_), Some(_)) => {
                (significant <= fraction) == (self.priority == RoundingPriority::MorePrecision)
            }
            (fraction, _) => fraction.is_none(),
        }
    }
}

/// PluralRules and RelativeTimeFormat share NumberFormat's default digit options.
pub(crate) fn default_rounded(value: f64) -> Result<Decimal, String> {
    rounded_decimal(value, &NumberOptions::default(), None, None).map(|(dec, _)| dec)
}

pub(crate) fn rounded_decimal(
    value: f64,
    options: &NumberOptions,
    compact: Option<&CompactDecimalFormatter>,
    currency_digits: Option<u8>,
) -> Result<(Decimal, u8), String> {
    let mut dec = Decimal::try_from_f64(value, FloatPrecision::RoundTrip)
        .map_err(|e| format!("invalid decimal {value}: {e}"))?;
    if options.style == NumberStyle::Percent {
        // Shift in decimal to avoid binary multiplication error. Drop the shifted leading zero.
        dec.multiply_pow10(2);
        dec.trim_start();
    }
    let limits = DigitLimits::new(options, currency_digits);
    let (min_fraction, max_fraction) = limits.fraction.unwrap_or_default();
    let (min_significant, max_significant) = limits.significant.unwrap_or_default();
    let positions = |exponent: u8, magnitude: i16| {
        (
            i16::from(exponent) - i16::from(max_fraction),
            magnitude + 1 - i16::from(max_significant),
        )
    };
    let magnitude = dec.nonzero_magnitude_start();
    let mut exponent = compact.map_or(0, |f| f.compact_exponent_for_magnitude(magnitude));
    let (fraction, significant) = positions(exponent, magnitude);
    let position = if limits.prefers_significant(fraction, significant) {
        significant
    } else {
        fraction
    };
    dec.round_with_mode(position, options.rounding_mode.signed());
    // A carry can change the compact pattern, for example 999.9 to 1K. A number that
    // rounds to zero keeps the choice that its own magnitude made.
    let carried = if dec.absolute.is_zero() {
        magnitude
    } else {
        dec.nonzero_magnitude_start()
    };
    if let Some(f) = compact {
        if carried != magnitude {
            exponent = f.compact_exponent_for_magnitude(carried);
        }
        dec.multiply_pow10(-i16::from(exponent));
    }
    dec.trim_end();
    let (fraction, significant) = positions(exponent, carried);
    let min_position = if limits.prefers_significant(fraction, significant) {
        (carried - i16::from(exponent) + 1 - i16::from(min_significant)).min(0)
    } else {
        -i16::from(min_fraction)
    };
    if let Some(f) = compact {
        // Some locales spell out one unit, such as French “mille”. Padding can
        // select a different plural pattern even though there are no digits to pad.
        if min_position < 0 && exponent > 0 && dec == Decimal::from(1) {
            let one = f
                .format_with_exponent(&dec, exponent)
                .map_err(|e| e.to_string())?;
            if NumberPattern::capture(one)?.number.is_empty() {
                return Ok((dec, exponent));
            }
        }
    }
    dec.pad_end(min_position);
    if options.trailing_zero_display == TrailingZeroDisplay::StripIfInteger {
        // ECMA-402 tests the rounded significand, including any change in compact exponent.
        dec.trim_end_if_integer();
    }
    dec.pad_start(options.min_integer_digits.into());
    Ok((dec, exponent))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_scaling_avoids_binary_float_artifacts_and_applies_before_rounding() {
        let mut options = NumberOptions {
            style: NumberStyle::Percent,
            ..Default::default()
        };
        for (value, min, max, expected) in [
            (0.5, None, None, "50"),
            (0.14, None, Some(20), "14"),
            (-0.1234, None, None, "-12"),
            (0.005, None, None, "1"),
            (-0.1234, None, Some(2), "-12.34"),
            (-0.1234, None, Some(1), "-12.3"),
            (0.005, None, Some(1), "0.5"),
            (0.5, Some(2), Some(2), "50.00"),
            (0.12001, None, Some(2), "12"),
            (12.0, None, None, "1200"),
        ] {
            options.min_fraction_digits = min;
            options.max_fraction_digits = max;
            let (dec, _) = rounded_decimal(value, &options, None, None).unwrap();
            assert_eq!(dec.to_string(), expected);
        }
    }

    #[test]
    fn rounding_mode_selects_how_ties_and_non_ties_round() {
        // Non-ties distinguish directed modes, and both even and odd ties distinguish halfEven.
        let table = [
            ("ceil", ["2", "-1", "2", "-1", "3"]),
            ("floor", ["1", "-2", "1", "-2", "2"]),
            ("expand", ["2", "-2", "2", "-2", "3"]),
            ("trunc", ["1", "-1", "1", "-1", "2"]),
            ("halfCeil", ["1", "-1", "2", "-1", "3"]),
            ("halfFloor", ["1", "-1", "1", "-2", "2"]),
            ("halfExpand", ["1", "-1", "2", "-2", "3"]),
            ("halfTrunc", ["1", "-1", "1", "-1", "2"]),
            ("halfEven", ["1", "-1", "2", "-2", "2"]),
        ];
        for (name, want) in table {
            let options = NumberOptions {
                max_fraction_digits: Some(0),
                rounding_mode: RoundingMode::from_name(name).unwrap(),
                ..Default::default()
            };
            for (value, want) in [1.1, -1.1, 1.5, -1.5, 2.5].into_iter().zip(want) {
                let (dec, _) = rounded_decimal(value, &options, None, None).unwrap();
                assert_eq!(dec.to_string(), want, "{name} of {value}");
            }
        }
        assert!(RoundingMode::from_name("bogus").is_none());
    }

    #[test]
    fn digit_limits_follow_style_notation_and_the_given_options() {
        let percent = NumberOptions {
            style: NumberStyle::Percent,
            ..Default::default()
        };
        let limits = |options: NumberOptions| {
            let limits = DigitLimits::new(&options, None);
            (limits.fraction, limits.significant)
        };
        assert_eq!(limits(percent.clone()), (Some((0, 0)), None));
        let min = NumberOptions {
            min_fraction_digits: Some(2),
            ..percent.clone()
        };
        assert_eq!(limits(min), (Some((2, 2)), None));
        let max = NumberOptions {
            max_fraction_digits: Some(1),
            ..percent.clone()
        };
        assert_eq!(limits(max), (Some((0, 1)), None));
        let compact = NumberOptions {
            notation: NumberNotation::CompactShort,
            ..percent.clone()
        };
        assert_eq!(limits(compact.clone()), (Some((0, 0)), Some((1, 2))));
        let significant = NumberOptions {
            min_significant_digits: Some(3),
            ..compact.clone()
        };
        assert_eq!(limits(significant.clone()), (None, Some((3, 21))));
        let both = NumberOptions {
            rounding_priority: RoundingPriority::LessPrecision,
            ..significant
        };
        assert_eq!(limits(both), (Some((0, 0)), Some((3, 21))));

        // Resolved options resolve to themselves.
        for options in [percent, compact] {
            let first = DigitLimits::new(&options, None);
            let mut resolved = options;
            first.store(&mut resolved);
            assert_eq!(DigitLimits::new(&resolved, None), first);
        }
    }
}
