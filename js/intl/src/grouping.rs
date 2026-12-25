//! ECMA-402 `useGrouping`, including the choice that overrides a locale's own minimum.

use icu_decimal::options::GroupingStrategy;
use icu_decimal::provider::{
    DecimalCompactLongV1, DecimalCompactShortV1, DecimalDigitsV1, DecimalSymbolsV1, GroupingSizes,
};
use icu_plurals::provider::PluralsCardinalV1;
use icu_provider::prelude::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Grouping {
    /// The locale's preference. Compact notation groups like [`Self::Min2`].
    #[default]
    Auto,
    /// Group a number only when two digits or more precede its first separator.
    Min2,
    Always,
    Never,
}

impl Grouping {
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "auto" => Self::Auto,
            "min2" => Self::Min2,
            "always" => Self::Always,
            _ => return None,
        })
    }

    /// The name that `resolvedOptions` reports. Without grouping it reports `false`.
    pub fn name(self) -> Option<&'static str> {
        match self {
            Self::Auto => Some("auto"),
            Self::Min2 => Some("min2"),
            Self::Always => Some("always"),
            Self::Never => None,
        }
    }

    pub(crate) fn strategy(self, compact: bool) -> GroupingStrategy {
        match self {
            Self::Auto if compact => GroupingStrategy::Min2,
            Self::Auto => GroupingStrategy::Auto,
            Self::Min2 => GroupingStrategy::Min2,
            Self::Always => GroupingStrategy::Always,
            Self::Never => GroupingStrategy::Never,
        }
    }
}

// ICU applies a locale's minimum, such as two digits in Spanish, even when it groups
// always. Lift that minimum from the symbols that the formatter loads.
pub(crate) struct GroupingProvider<P> {
    pub(crate) data: P,
    pub(crate) grouping: Grouping,
}

impl<P: DataProvider<DecimalSymbolsV1>> DataProvider<DecimalSymbolsV1> for GroupingProvider<P> {
    fn load(&self, req: DataRequest) -> Result<DataResponse<DecimalSymbolsV1>, DataError> {
        let mut response = self.data.load(req)?;
        if self.grouping == Grouping::Always {
            response.payload = response.payload.map_project(|mut symbols, _| {
                symbols.grouping_sizes = GroupingSizes {
                    min_grouping: 1,
                    ..symbols.grouping_sizes
                };
                symbols
            });
        }
        Ok(response)
    }
}

macro_rules! forward {
    ($($marker:ty),*) => {$(
        impl<P: DataProvider<$marker>> DataProvider<$marker> for GroupingProvider<P> {
            fn load(&self, req: DataRequest) -> Result<DataResponse<$marker>, DataError> {
                self.data.load(req)
            }
        }
    )*};
}
forward!(
    DecimalDigitsV1,
    DecimalCompactShortV1,
    DecimalCompactLongV1,
    PluralsCardinalV1
);
