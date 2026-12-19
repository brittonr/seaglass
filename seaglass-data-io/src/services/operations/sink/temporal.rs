//! Typed Excel cells for naive dates, datetimes, and times of day.
//!
//! Frames hold a date as days, a datetime as ticks since the Unix epoch, and a
//! time as nanoseconds since midnight. Writing those integers, or their decimal
//! text, into a workbook shows `19727` where the data says `2024-01-05`; a typed
//! cell stores an Excel serial number under a date or clock number format instead.

use polars::prelude::{AnyValue, TimeUnit};
use rust_xlsxwriter::{Format, Worksheet, XlsxError};

/// Days from Excel's day zero (1899-12-30) to the Unix epoch.
const EXCEL_UNIX_EPOCH_SERIAL: f64 = 25_569.0;
/// First serial after Excel's phantom 1900-02-29.
const EXCEL_1900_MARCH_FIRST_SERIAL: f64 = 61.0;
/// 9999-12-31, the last date Excel can display.
const MAX_EXCEL_DATE_SERIAL: f64 = 2_958_465.0;
const NANOS_PER_DAY: f64 = 86_400_000_000_000.0;
const MICROS_PER_DAY: f64 = 86_400_000_000.0;
const MILLIS_PER_DAY: f64 = 86_400_000.0;
const DATE_FORMAT: &str = "yyyy-mm-dd";
const DATETIME_FORMAT: &str = "yyyy-mm-dd hh:mm:ss";
const TIME_FORMAT: &str = "hh:mm:ss";

/// Which number format displays a serial.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExcelTemporalKind {
    Date,
    DateTime,
    Time,
}

/// A naive date, datetime, or time of day as an Excel serial number.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExcelTemporal {
    pub serial: f64,
    pub kind: ExcelTemporalKind,
}

fn ticks_per_day(unit: TimeUnit) -> f64 {
    match unit {
        TimeUnit::Nanoseconds => NANOS_PER_DAY,
        TimeUnit::Microseconds => MICROS_PER_DAY,
        TimeUnit::Milliseconds => MILLIS_PER_DAY,
    }
}

/// Excel serial for a naive date, datetime, or time of day.
///
/// `None` when the value is none of those, is timezone-aware, or lies outside
/// Excel's 1900 date system; callers then write calendar text instead.
pub fn excel_temporal(value: &AnyValue<'_>) -> Option<ExcelTemporal> {
    let (unix_serial, kind) = match value {
        AnyValue::Time(nanos) => return time_of_day(*nanos),
        AnyValue::Date(days) => (f64::from(*days), ExcelTemporalKind::Date),
        AnyValue::Datetime(ticks, unit, None) | AnyValue::DatetimeOwned(ticks, unit, None) => (
            *ticks as f64 / ticks_per_day(*unit),
            ExcelTemporalKind::DateTime,
        ),
        _ => return None,
    };
    let true_serial = unix_serial + EXCEL_UNIX_EPOCH_SERIAL;
    // Excel counts a phantom 1900-02-29, which shifts every earlier date by one.
    let serial = if true_serial < EXCEL_1900_MARCH_FIRST_SERIAL {
        true_serial - 1.0
    } else {
        true_serial
    };
    (serial.is_finite() && (1.0..=MAX_EXCEL_DATE_SERIAL).contains(&serial))
        .then_some(ExcelTemporal { serial, kind })
}

/// A time of day is the fraction of a day since midnight.
fn time_of_day(nanos: i64) -> Option<ExcelTemporal> {
    let ticks = nanos as f64;
    (0.0..NANOS_PER_DAY)
        .contains(&ticks)
        .then_some(ExcelTemporal {
            serial: ticks / NANOS_PER_DAY,
            kind: ExcelTemporalKind::Time,
        })
}

/// Date number formats, built once per worksheet.
pub struct ExcelTemporalFormats {
    date: Format,
    datetime: Format,
    time: Format,
}

impl Default for ExcelTemporalFormats {
    fn default() -> Self {
        Self {
            date: Format::new().set_num_format(DATE_FORMAT),
            datetime: Format::new().set_num_format(DATETIME_FORMAT),
            time: Format::new().set_num_format(TIME_FORMAT),
        }
    }
}

impl ExcelTemporalFormats {
    /// Write `value` as a typed date cell.
    ///
    /// Returns `false`, writing nothing, when [`excel_temporal`] has no serial
    /// for it.
    pub fn write(
        &self,
        worksheet: &mut Worksheet,
        position: (u32, u16),
        value: &AnyValue<'_>,
    ) -> Result<bool, XlsxError> {
        let Some(temporal) = excel_temporal(value) else {
            return Ok(false);
        };
        let format = match temporal.kind {
            ExcelTemporalKind::Date => &self.date,
            ExcelTemporalKind::DateTime => &self.datetime,
            ExcelTemporalKind::Time => &self.time,
        };
        worksheet.write_number_with_format(position.0, position.1, temporal.serial, format)?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use polars::prelude::TimeZone;

    const JAN_5_2024_DAYS: i32 = 19_727;
    const JAN_5_2024_SERIAL: f64 = 45_296.0;
    const TEN_THIRTY_MICROS: i64 = 1_704_450_600_000_000;
    // 1900-03-01 is the first date whose serial needs no phantom-day shift.
    const MARCH_FIRST_1900_DAYS: i32 = -25_508;
    const NINE_THIRTY_NANOS: i64 = 34_200_000_000_000;

    fn serial_of(value: &AnyValue<'_>) -> Option<f64> {
        excel_temporal(value).map(|temporal| temporal.serial)
    }

    #[test]
    fn dates_and_datetimes_become_excel_serials() {
        let date = excel_temporal(&AnyValue::Date(JAN_5_2024_DAYS)).expect("date serial");
        assert_eq!(date.serial, JAN_5_2024_SERIAL);
        assert_eq!(date.kind, ExcelTemporalKind::Date);

        let datetime = excel_temporal(&AnyValue::Datetime(
            TEN_THIRTY_MICROS,
            TimeUnit::Microseconds,
            None,
        ))
        .expect("datetime serial");
        assert_eq!(datetime.serial, JAN_5_2024_SERIAL + 0.4375);
        assert_eq!(datetime.kind, ExcelTemporalKind::DateTime);

        let millis = AnyValue::Datetime(TEN_THIRTY_MICROS / 1_000, TimeUnit::Milliseconds, None);
        assert_eq!(serial_of(&millis), Some(JAN_5_2024_SERIAL + 0.4375));
        let owned = AnyValue::DatetimeOwned(TEN_THIRTY_MICROS, TimeUnit::Microseconds, None);
        assert_eq!(serial_of(&owned), Some(JAN_5_2024_SERIAL + 0.4375));
    }

    #[test]
    fn early_1900_dates_skip_excels_phantom_leap_day() {
        assert_eq!(
            serial_of(&AnyValue::Date(MARCH_FIRST_1900_DAYS)),
            Some(61.0)
        );
        assert_eq!(
            serial_of(&AnyValue::Date(MARCH_FIRST_1900_DAYS - 1)),
            Some(59.0)
        );
        assert_eq!(
            serial_of(&AnyValue::Date(MARCH_FIRST_1900_DAYS - 59)),
            Some(1.0)
        );
    }

    #[test]
    fn times_of_day_become_fractions_of_a_day() {
        let time = excel_temporal(&AnyValue::Time(NINE_THIRTY_NANOS)).expect("time serial");
        assert_eq!(time.serial, 34_200.0 / 86_400.0);
        assert_eq!(time.kind, ExcelTemporalKind::Time);
        assert_eq!(serial_of(&AnyValue::Time(0)), Some(0.0));

        let last_nanosecond = NANOS_PER_DAY as i64 - 1;
        assert!(serial_of(&AnyValue::Time(last_nanosecond)).is_some_and(|serial| serial < 1.0));
    }

    #[test]
    fn times_outside_one_day_have_no_serial() {
        assert_eq!(serial_of(&AnyValue::Time(-1)), None);
        assert_eq!(serial_of(&AnyValue::Time(NANOS_PER_DAY as i64)), None);
    }

    #[test]
    fn values_excel_cannot_show_have_no_serial() {
        let before_1900 = AnyValue::Date(MARCH_FIRST_1900_DAYS - 60);
        assert_eq!(serial_of(&before_1900), None);
        let after_9999 = AnyValue::Date(i32::MAX);
        assert_eq!(serial_of(&after_9999), None);
        assert_eq!(serial_of(&AnyValue::Int32(JAN_5_2024_DAYS)), None);
        assert_eq!(serial_of(&AnyValue::Null), None);

        let utc = TimeZone::UTC;
        let aware = AnyValue::Datetime(TEN_THIRTY_MICROS, TimeUnit::Microseconds, Some(&utc));
        assert_eq!(serial_of(&aware), None, "Excel has no time zones");
    }
}
