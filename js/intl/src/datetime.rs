use crate::FormatPart;
use chrono::{Datelike, Offset, TimeZone as ChronoTzTrait, Timelike};
use chrono_tz::Tz;
use icu_calendar::{Calendar, Date};
use icu_datetime::fieldsets::builder::{DateFields, FieldSetBuilder, ZoneStyle};
use icu_datetime::fieldsets::enums::CompositeFieldSet;
use icu_datetime::input::{DateTime, Time, ZonedDateTime};
use icu_datetime::options::{Length, SubsecondDigits, TimePrecision, YearStyle};
use icu_datetime::provider::fields::{FieldLength, FieldSymbol, Hour};
use icu_datetime::provider::names::{MonthNames, WeekdayNames};
use icu_datetime::provider::pattern::{runtime::Pattern, PatternItem};
use icu_datetime::provider::semantic_skeletons::marker_attrs;
use icu_datetime::{parts, DateTimeFormatter, DateTimeFormatterPreferences};
use icu_locale_core::extensions::unicode::key;
use icu_locale_core::{subtags::Subtag, Locale};
use icu_provider::prelude::*;
use icu_time::zone::UtcOffset;
use std::any::TypeId;
use std::fmt::{self, Write as _};
use writeable::adapters::CoreWriteAsPartsWrite;
use writeable::{Part, PartsWrite};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StyleLength {
    Full,
    Long,
    Medium,
    Short,
}

impl StyleLength {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Long => "long",
            Self::Medium => "medium",
            Self::Short => "short",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct DateTimeOptions {
    pub date_style: Option<StyleLength>,
    pub time_style: Option<StyleLength>,
    pub time_zone: Option<String>,
    pub hour_cycle: Option<HourCycle>,
    pub components: DateComponents,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Width {
    Numeric,
    TwoDigit,
    Long,
    Short,
    Narrow,
}

impl Width {
    fn name(self) -> Option<&'static str> {
        match self {
            Self::Long => Some("long"),
            Self::Short => Some("short"),
            Self::Narrow => Some("narrow"),
            Self::Numeric | Self::TwoDigit => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct DateComponents {
    weekday: Option<Width>,
    year: Option<Width>,
    month: Option<Width>,
    day: Option<Width>,
    hour: Option<Width>,
    minute: Option<Width>,
    second: Option<Width>,
    /// ECMA-402 `fractionalSecondDigits`, from 1 to 3.
    pub fractional_second_digits: Option<u8>,
    zone: Option<ZoneName>,
}

/// How to write a time zone. The packed data has no long or generic zone names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum ZoneName {
    Short,
    ShortOffset,
    LongOffset,
}

impl ZoneName {
    fn name(self) -> &'static str {
        match self {
            Self::Short => "short",
            Self::ShortOffset => "shortOffset",
            Self::LongOffset => "longOffset",
        }
    }

    fn style(self) -> ZoneStyle {
        match self {
            Self::Short => ZoneStyle::SpecificShort,
            Self::ShortOffset => ZoneStyle::LocalizedOffsetShort,
            Self::LongOffset => ZoneStyle::LocalizedOffsetLong,
        }
    }
}

/// The clock that `hour12` or `hourCycle` asks for in place of the locale's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HourCycle {
    H11,
    H12,
    H23,
    /// The locale's choice of a 12-hour or a 24-hour clock.
    Clock12,
    Clock24,
}

impl HourCycle {
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "h11" => Self::H11,
            "h12" => Self::H12,
            // ICU4X has no clock that counts midnight as 24.
            "h23" | "h24" => Self::H23,
            _ => return None,
        })
    }

    /// Override the clock of `prefs`. The resolved locale keeps an `hc` keyword only when
    /// it asks for the same clock.
    pub(crate) fn apply(self, prefs: &mut DateTimeFormatterPreferences, locale: &mut Locale) {
        let (cycle, name) = match self {
            Self::H11 => (icu_datetime::preferences::HourCycle::H11, "h11"),
            Self::H12 => (icu_datetime::preferences::HourCycle::H12, "h12"),
            Self::H23 => (icu_datetime::preferences::HourCycle::H23, "h23"),
            Self::Clock12 => (icu_datetime::preferences::HourCycle::Clock12, ""),
            Self::Clock24 => (icu_datetime::preferences::HourCycle::Clock24, ""),
        };
        prefs.hour_cycle = Some(cycle);
        let keywords = &mut locale.extensions.unicode.keywords;
        if keywords
            .get(&key!("hc"))
            .is_some_and(|v| v.to_string() != name)
        {
            keywords.remove(key!("hc"));
        }
    }
}

impl DateTimeOptions {
    pub fn validate_styles(&self) -> Result<(), &'static str> {
        if self.components != DateComponents::default()
            && (self.date_style.is_some() || self.time_style.is_some())
        {
            return Err("DateTimeFormat cannot combine date or time fields with styles");
        }
        Ok(())
    }

    pub(crate) fn fieldset(&self) -> Result<CompositeFieldSet, String> {
        self.validate_styles()?;
        let mut fields = FieldSetBuilder::new();
        if self.date_style.is_none() && self.time_style.is_none() {
            self.components.apply(&mut fields);
        } else {
            if let Some(date) = self.date_style {
                fields.date_fields = Some(if date == StyleLength::Full {
                    DateFields::YMDE
                } else {
                    DateFields::YMD
                });
                fields.length = Some(match date {
                    StyleLength::Full | StyleLength::Long => Length::Long,
                    StyleLength::Medium => Length::Medium,
                    StyleLength::Short => Length::Short,
                });
            }
            if let Some(time) = self.time_style {
                fields.time_precision = Some(if time == StyleLength::Short {
                    TimePrecision::Minute
                } else {
                    TimePrecision::Second
                });
                if matches!(time, StyleLength::Long | StyleLength::Full) {
                    // The packed data only has short zone names.
                    fields.zone_style = Some(ZoneStyle::SpecificShort);
                }
            }
        }
        fields.build_composite().map_err(|e| e.to_string())
    }
}

impl DateComponents {
    #[inline]
    pub(crate) fn pack(self) -> [u8; 9] {
        let enc = |w: Option<Width>| w.map_or(0xff, |v| v as u8);
        [
            enc(self.weekday),
            enc(self.year),
            enc(self.month),
            enc(self.day),
            enc(self.hour),
            enc(self.minute),
            enc(self.second),
            self.fractional_second_digits.unwrap_or(0),
            self.zone.map_or(0xff, |zone| zone as u8),
        ]
    }

    pub fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
        if key == "timeZoneName" {
            self.zone = Some(match value {
                "short" | "long" | "shortGeneric" | "longGeneric" => ZoneName::Short,
                "shortOffset" => ZoneName::ShortOffset,
                "longOffset" => ZoneName::LongOffset,
                _ => return Err(format!("invalid DateTimeFormat {key}: {value}")),
            });
            return Ok(());
        }
        let field = match key {
            "weekday" => &mut self.weekday,
            "year" => &mut self.year,
            "month" => &mut self.month,
            "day" => &mut self.day,
            "hour" => &mut self.hour,
            "minute" => &mut self.minute,
            "second" => &mut self.second,
            _ => return Err(format!("unknown DateTimeFormat field: {key}")),
        };
        *field = Some(match (key, value) {
            ("month" | "weekday", "short") => Width::Short,
            ("month" | "weekday", "long") => Width::Long,
            ("month" | "weekday", "narrow") => Width::Narrow,
            (key, "numeric") if key != "weekday" => Width::Numeric,
            (key, "2-digit") if key != "weekday" => Width::TwoDigit,
            _ => return Err(format!("invalid DateTimeFormat {key}: {value}")),
        });
        Ok(())
    }

    /// ICU4X pads the date and the time together or not at all, so padding is ours.
    fn padded(self, part: Part) -> bool {
        let width = match part {
            parts::MONTH => self.month,
            parts::DAY => self.day,
            parts::HOUR => self.hour,
            _ => None,
        };
        width == Some(Width::TwoDigit)
    }

    /// ICU4X writes a weekday with only an hour on the 12-hour clock in every locale.
    /// Answer the hour alone, whose pattern has the locale's own clock.
    pub(crate) fn hour_beside_weekday(self) -> Option<DateTimeOptions> {
        let hour = Self {
            hour: self.hour,
            ..Self::default()
        };
        let weekday = Self {
            weekday: self.weekday,
            ..hour
        };
        let alone = self.hour.is_some() && self.weekday.is_some() && self == weekday;
        alone.then(|| DateTimeOptions {
            components: hour,
            ..Default::default()
        })
    }

    pub(crate) fn needs_padding(self) -> bool {
        [parts::MONTH, parts::DAY, parts::HOUR]
            .into_iter()
            .any(|part| self.padded(part))
    }

    /// Every ICU time starts at the hour and shows each unit down to its precision.
    fn time_precision(self) -> Option<TimePrecision> {
        if let Some(digits) = self.fractional_second_digits {
            return Some(TimePrecision::Subsecond(match digits {
                1 => SubsecondDigits::S1,
                2 => SubsecondDigits::S2,
                _ => SubsecondDigits::S3,
            }));
        }
        if self.second.is_some() {
            Some(TimePrecision::Second)
        } else if self.minute.is_some() {
            Some(TimePrecision::Minute)
        } else {
            self.hour.map(|_| TimePrecision::Hour)
        }
    }

    fn apply(mut self, fields: &mut FieldSetBuilder) {
        // A zone name alone still needs a date to stand beside.
        if (Self { zone: None, ..self }) == Self::default() {
            self.year = Some(Width::Numeric);
            self.month = Some(Width::Numeric);
            self.day = Some(Width::Numeric);
        }
        fields.time_precision = self.time_precision();
        fields.zone_style = self.zone.map(ZoneName::style);
        // ICU uses the closest available field set for sparse combinations.
        let date = match (self.year, self.month, self.day, self.weekday) {
            (None, None, None, None) => None,
            (Some(_), _, _, Some(_)) => Some(DateFields::YMDE),
            (_, Some(_), _, Some(_)) => Some(DateFields::MDE),
            (_, _, Some(_), Some(_)) => Some(DateFields::DE),
            (_, _, _, Some(_)) => Some(DateFields::E),
            (Some(_), _, Some(_), _) => Some(DateFields::YMD),
            (Some(_), Some(_), _, _) => Some(DateFields::YM),
            (Some(_), _, _, _) => Some(DateFields::Y),
            (_, Some(_), Some(_), _) => Some(DateFields::MD),
            (_, Some(_), _, _) => Some(DateFields::M),
            _ => Some(DateFields::D),
        };
        // A time or a zone needs a day beside it.
        let needs_day = fields.time_precision.is_some() || fields.zone_style.is_some();
        fields.date_fields = match date {
            Some(DateFields::Y | DateFields::YM) if needs_day => Some(DateFields::YMD),
            Some(DateFields::M) if needs_day => Some(DateFields::MD),
            date => date,
        };
        fields.length = Some(match (self.month, self.weekday) {
            (Some(Width::Long | Width::Short | Width::Narrow), _) | (None, Some(Width::Long)) => {
                Length::Long
            }
            (None, Some(_)) => Length::Medium,
            _ => Length::Short,
        });
        if self.year == Some(Width::Numeric) {
            fields.year_style = Some(YearStyle::Full);
        }
    }
}

/// The pattern is shared across time zones. Each formatter keeps its own zone.
pub struct DateTimePattern {
    pub locale: String,
    pub calendar: &'static str,
    pub numbering_system: Subtag,
    pub hour_cycle: Option<&'static str>,
    pub weekday: Option<&'static str>,
    pub era: Option<&'static str>,
    pub year: Option<&'static str>,
    pub month: Option<&'static str>,
    pub day: Option<&'static str>,
    pub hour: Option<&'static str>,
    pub minute: Option<&'static str>,
    pub second: Option<&'static str>,
    pub fractional_second_digits: Option<u8>,
    pub time_zone_name: Option<&'static str>,
    pub date_style: Option<StyleLength>,
    pub time_style: Option<StyleLength>,
}

impl DateTimePattern {
    pub(crate) fn new(
        formatter: &DateTimeFormatter<CompositeFieldSet>,
        locale: Locale,
        options: &DateTimeOptions,
        numbering_system: Subtag,
    ) -> Result<Self, String> {
        let calendar = formatter
            .calendar()
            .calendar_algorithm()
            .ok_or("DateTimeFormatter has no calendar identifier")?
            .as_str();
        let mut resolved = DateTimePattern {
            locale: resolved_locale(locale, calendar, numbering_system.as_str()),
            calendar,
            numbering_system,
            hour_cycle: None,
            weekday: options.components.weekday.and_then(Width::name),
            era: None,
            year: None,
            month: options.components.month.and_then(Width::name),
            day: None,
            hour: None,
            minute: None,
            second: None,
            fractional_second_digits: options.components.fractional_second_digits,
            time_zone_name: options.components.zone.map(ZoneName::name),
            date_style: options.date_style,
            time_style: options.time_style,
        };
        if options.date_style.is_none() || options.time_style.is_some() {
            resolved.read_fields(formatter, options.components);
        }
        Ok(resolved)
    }

    fn read_fields(
        &mut self,
        formatter: &DateTimeFormatter<CompositeFieldSet>,
        components: DateComponents,
    ) {
        // ICU4X selects a pattern for a date. Use a fixed modern year so a
        // historical era or the host clock cannot affect the reported fields.
        let date = Date::try_new_iso(2000, 1, 1).expect("valid reference date");
        let time = Time::start_of_day();
        let sample = ZonedDateTime {
            date: date.to_any(),
            time,
            zone: icu_time::TimeZoneInfo::utc().at_date_time(DateTime { date, time }),
        };
        let pattern: Pattern = formatter.format(&sample).pattern().into();
        for item in pattern.items.iter() {
            let PatternItem::Field(field) = item else {
                continue;
            };
            if let FieldSymbol::Hour(hour) = field.symbol {
                self.hour_cycle = Some(match hour {
                    Hour::H11 => "h11",
                    Hour::H12 => "h12",
                    Hour::H23 => "h23",
                });
            }
            if self.date_style.is_some() || self.time_style.is_some() {
                continue;
            }
            let part = match field.symbol {
                FieldSymbol::Month(_) => parts::MONTH,
                FieldSymbol::Day(_) => parts::DAY,
                FieldSymbol::Hour(_) => parts::HOUR,
                _ => parts::YEAR,
            };
            let width = if field.length == FieldLength::Two || components.padded(part) {
                "2-digit"
            } else {
                "numeric"
            };
            match field.symbol {
                FieldSymbol::Era => {
                    self.era = Some(match field.length {
                        FieldLength::Four => "long",
                        FieldLength::Five => "narrow",
                        _ => "short",
                    })
                }
                FieldSymbol::Year(_) => self.year = Some(width),
                // A locale can use a number and a literal suffix for a named month.
                FieldSymbol::Month(_)
                    if matches!(field.length, FieldLength::One | FieldLength::Two) =>
                {
                    self.month = Some(width);
                }
                FieldSymbol::Day(_) => self.day = Some(width),
                FieldSymbol::Hour(_) => self.hour = Some(width),
                FieldSymbol::Minute => self.minute = Some(width),
                FieldSymbol::Second(_) | FieldSymbol::DecimalSecond(_) => {
                    self.second = Some(width);
                }
                _ => {}
            }
        }
    }
}

fn resolved_locale(mut locale: Locale, calendar: &str, numbering_system: &str) -> String {
    let unicode = &mut locale.extensions.unicode;
    unicode.attributes.clear();
    for (key, value) in unicode.keywords.clear().iter() {
        let supported = match key.as_str() {
            "ca" => *value == calendar,
            "nu" => *value == numbering_system,
            "hc" => ["h11", "h12", "h23"].iter().any(|cycle| value == cycle),
            _ => false,
        };
        if supported {
            unicode.keywords.set(*key, value.clone());
        }
    }
    locale.to_string()
}

// ICU selects a single pattern length. Resolve the two name widths independently
// when loading that pattern's data, preserving its grammatical context.
pub(crate) struct DateProvider<P> {
    pub(crate) data: P,
    pub(crate) components: DateComponents,
}

impl<M: DataMarker, P: DataProvider<M>> DataProvider<M> for DateProvider<P> {
    fn load(&self, mut request: DataRequest) -> Result<DataResponse<M>, DataError> {
        let kind = TypeId::of::<M::DataStruct>();
        let width = if kind == TypeId::of::<WeekdayNames>() {
            self.components.weekday
        } else if kind == TypeId::of::<MonthNames>() {
            self.components.month
        } else {
            None
        };
        let length = match width {
            Some(Width::Long) => marker_attrs::Length::Wide,
            Some(Width::Short) => marker_attrs::Length::Abbr,
            Some(Width::Narrow) => marker_attrs::Length::Narrow,
            _ => return self.data.load(request),
        };
        if let Some((context, original)) =
            marker_attrs::name_marker_attr_info(request.id.marker_attributes)
        {
            // Numeric patterns can supply the month suffix as a separate literal.
            if original != marker_attrs::Length::Numeric {
                request.id.marker_attributes = marker_attrs::name_attr_for(context, length);
            }
        }
        self.data.load(request)
    }
}

/// Pads a single digit in each part that asks for two.
pub(crate) struct PaddedParts<'a, S> {
    pub(crate) sink: &'a mut S,
    pub(crate) components: DateComponents,
    /// Zero in the formatter's numbering system.
    pub(crate) zero: &'a str,
}

impl<S: PartsWrite> fmt::Write for PaddedParts<'_, S> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.sink.write_str(text)
    }
}

impl<S: PartsWrite> PartsWrite for PaddedParts<'_, S> {
    type SubPartsWrite = CoreWriteAsPartsWrite<crate::blob::StackLocale>;

    fn with_part(
        &mut self,
        part: Part,
        mut write: impl FnMut(&mut Self::SubPartsWrite) -> fmt::Result,
    ) -> fmt::Result {
        let mut text = CoreWriteAsPartsWrite(crate::blob::StackLocale::empty());
        write(&mut text)?;
        let text = text.0.as_str();
        let mut chars = text.chars();
        let digit = chars.next().is_some_and(char::is_numeric) && chars.next().is_none();
        self.sink.with_part(part, |w| {
            if digit && self.components.padded(part) {
                w.write_str(self.zero)?;
            }
            w.write_str(text)
        })
    }
}

#[derive(Default)]
pub(crate) struct DateParts(pub(crate) Vec<FormatPart>);

/// Fast proleptic Gregorian decomposition for UTC timestamps within chrono's safe range,
/// falling back to `chrono` for non-UTC zones or extreme out-of-range timestamps.
#[inline]
pub(crate) fn resolve_datetime_fields(
    tz: Tz,
    epoch_ms: i64,
) -> Result<(i32, u8, u8, u8, u8, u8, UtcOffset), String> {
    let secs = epoch_ms.div_euclid(1000);
    if tz == Tz::UTC {
        let days = secs.div_euclid(86_400);
        if (-95_000_000..=95_000_000).contains(&days) {
            let sod = secs.rem_euclid(86_400) as u32;
            let (year, month, day) = exact_num::date::civil(days);
            let hour = (sod / 3_600) as u8;
            let rem = sod % 3_600;
            let minute = (rem / 60) as u8;
            let second = (rem % 60) as u8;
            return Ok((
                year as i32,
                month as u8,
                day as u8,
                hour,
                minute,
                second,
                UtcOffset::zero(),
            ));
        }
    }
    let nanos = (epoch_ms.rem_euclid(1000) as u32) * 1_000_000;
    let utc_dt = chrono::DateTime::from_timestamp(secs, nanos)
        .ok_or_else(|| format!("timestamp out of range: {epoch_ms}"))?;
    let local = tz.from_utc_datetime(&utc_dt.naive_utc());
    let offset_secs = local.offset().fix().local_minus_utc();
    let utc_off = UtcOffset::try_from_seconds(offset_secs)
        .map_err(|e| format!("invalid UTC offset {offset_secs}: {e}"))?;
    Ok((
        local.year(),
        local.month() as u8,
        local.day() as u8,
        local.hour() as u8,
        local.minute() as u8,
        local.second() as u8,
        utc_off,
    ))
}

impl DateParts {
    fn push(&mut self, part_type: &'static str, value: String) {
        if !value.is_empty() {
            self.0.push(FormatPart { part_type, value });
        }
    }

    #[inline]
    pub(crate) fn with_capacity(cap: usize) -> Self {
        Self(Vec::with_capacity(cap))
    }
}

impl fmt::Write for DateParts {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        if text.is_empty() {
            return Ok(());
        }
        if let Some(last) = self.0.last_mut().filter(|p| p.part_type == "literal") {
            last.value.push_str(text);
        } else {
            self.0.push(FormatPart {
                part_type: "literal",
                value: text.to_owned(),
            });
        }
        Ok(())
    }
}

impl PartsWrite for DateParts {
    // Nested number annotations belong to the enclosing calendar field.
    type SubPartsWrite = CoreWriteAsPartsWrite<crate::blob::StackLocale>;

    fn with_part(
        &mut self,
        part: Part,
        mut write: impl FnMut(&mut Self::SubPartsWrite) -> fmt::Result,
    ) -> fmt::Result {
        let mut text = CoreWriteAsPartsWrite(crate::blob::StackLocale::empty());
        write(&mut text)?;
        // ICU4X can leave an empty field before falling back to a GMT offset.
        let mut value = text.0.into_string();
        // ICU4X writes the fraction inside the second. ECMA-402 has a part for each.
        let point = value.find(|c: char| part == parts::SECOND && !c.is_numeric());
        let fraction = point.map(|at| value.split_off(at));
        self.push(part.value, value);
        if let Some(mut separator) = fraction {
            let digits = separator.split_off(separator.find(char::is_numeric).unwrap_or(0));
            self.push("literal", separator);
            self.push("fractionalSecond", digits);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_matches_the_zone_path_at_day_and_range_boundaries() {
        let gmt = "Etc/GMT".parse().unwrap();
        assert_ne!(gmt, Tz::UTC);
        for day in [
            -95_000_001i64,
            -95_000_000,
            -719_468,
            -1,
            0,
            95_000_000,
            95_000_001,
        ] {
            for ms in [0, 1, 45_296_789, 86_399_999] {
                let epoch = day * 86_400_000 + ms;
                assert_eq!(
                    resolve_datetime_fields(Tz::UTC, epoch).unwrap(),
                    resolve_datetime_fields(gmt, epoch).unwrap(),
                    "{epoch} ms",
                );
            }
        }
        for epoch in [i64::MIN, i64::MAX] {
            assert_eq!(
                resolve_datetime_fields(Tz::UTC, epoch).unwrap_err(),
                format!("timestamp out of range: {epoch}")
            );
        }
    }
}
