/// Context for naming the first offending value of one result column.
#[derive(Debug, Clone, Copy)]
struct MysqlCellContext<'a> {
    owner: &'a str,
    column: &'a MysqlColumnMeta,
    mapped: MysqlMappedType,
    zero_dates: MysqlZeroDates,
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "refusals build owned diagnostics, which is not const-compatible"
    )
)]
impl MysqlCellContext<'_> {
    fn refuse(&self, row: usize, found: &str) -> TransformRegistryError {
        local_endpoint_failed(
            MYSQL_SOURCE_FUNCTION,
            format!(
                "MySQL {} column {} row {} holds {found}, which the {} column cannot represent as {}",
                self.owner,
                self.column.name,
                row.saturating_add(1),
                mysql_column_type_label(self.column.column_type),
                self.mapped.label(),
            ),
        )
    }

    fn int64(&self, row: usize, cell: &MysqlCell) -> RegistryResult<Option<i64>> {
        match cell {
            MysqlCell::Null => Ok(None),
            MysqlCell::Int(number) => Ok(Some(*number)),
            MysqlCell::UInt(number) => i64::try_from(*number)
                .map(Some)
                .map_err(|_| self.refuse(row, "an unsigned value above the signed 64-bit range")),
            _ => Err(self.refuse(row, "a non-integer value")),
        }
    }

    fn uint64(&self, row: usize, cell: &MysqlCell) -> RegistryResult<Option<u64>> {
        match cell {
            MysqlCell::Null => Ok(None),
            MysqlCell::UInt(number) => Ok(Some(*number)),
            MysqlCell::Int(number) => u64::try_from(*number)
                .map(Some)
                .map_err(|_| self.refuse(row, "a negative value")),
            _ => Err(self.refuse(row, "a non-integer value")),
        }
    }

    fn boolean(&self, row: usize, cell: &MysqlCell) -> RegistryResult<Option<bool>> {
        match cell {
            MysqlCell::Null => Ok(None),
            MysqlCell::Int(0) | MysqlCell::UInt(0) => Ok(Some(false)),
            MysqlCell::Int(1) | MysqlCell::UInt(1) => Ok(Some(true)),
            MysqlCell::Int(_) | MysqlCell::UInt(_) => Err(self.refuse(row, "an integer other than 0 or 1")),
            _ => Err(self.refuse(row, "a non-integer value")),
        }
    }

    fn float64(&self, row: usize, cell: &MysqlCell) -> RegistryResult<Option<f64>> {
        match cell {
            MysqlCell::Null => Ok(None),
            MysqlCell::Float(number) => Ok(Some(*number)),
            _ => Err(self.refuse(row, "a non-floating-point value")),
        }
    }

    fn utf8(&self, row: usize, cell: &MysqlCell) -> RegistryResult<Option<String>> {
        match cell {
            MysqlCell::Null => Ok(None),
            MysqlCell::Bytes(bytes) => String::from_utf8(bytes.clone())
                .map(Some)
                .map_err(|_| self.refuse(row, "bytes that are not valid UTF-8")),
            _ => Err(self.refuse(row, "a non-text value")),
        }
    }

    fn binary(&self, row: usize, cell: &MysqlCell) -> RegistryResult<Option<Vec<u8>>> {
        match cell {
            MysqlCell::Null => Ok(None),
            MysqlCell::Bytes(bytes) => Ok(Some(bytes.clone())),
            _ => Err(self.refuse(row, "a non-byte value")),
        }
    }

    /// A validated calendar value, `None` for NULL or (when mapped) a zero/invalid date.
    fn calendar(&self, row: usize, cell: &MysqlCell) -> RegistryResult<Option<MysqlCalendarValue>> {
        match cell {
            MysqlCell::Null => Ok(None),
            MysqlCell::Calendar(value) if mysql_calendar_is_valid(value) => Ok(Some(*value)),
            MysqlCell::Calendar(_) if self.zero_dates == MysqlZeroDates::Null => Ok(None),
            MysqlCell::Calendar(_) => Err(local_endpoint_failed(
                MYSQL_SOURCE_FUNCTION,
                format!(
                    "MySQL {} column {} row {} holds a zero or invalid date; set zero_dates to null to read such values as NULL",
                    self.owner,
                    self.column.name,
                    row.saturating_add(1),
                ),
            )),
            _ => Err(self.refuse(row, "a non-date value")),
        }
    }

    fn date(&self, row: usize, cell: &MysqlCell) -> RegistryResult<Option<i32>> {
        self.calendar(row, cell)?
            .map(|value| {
                i32::try_from(mysql_days_from_civil(&value))
                    .map_err(|_| self.refuse(row, "a date outside the Date range"))
            })
            .transpose()
    }

    fn datetime(&self, row: usize, cell: &MysqlCell) -> RegistryResult<Option<i64>> {
        Ok(self.calendar(row, cell)?.map(|value| mysql_epoch_micros(&value)))
    }
}

fn mysql_cells<T>(
    rows: &[Vec<MysqlCell>],
    index: usize,
    convert: impl Fn(usize, &MysqlCell) -> RegistryResult<Option<T>>,
) -> RegistryResult<Vec<Option<T>>> {
    rows.iter()
        .enumerate()
        .map(|(row, cells)| {
            cells.get(index).map_or_else(
                || {
                    Err(local_endpoint_failed(
                        MYSQL_SOURCE_FUNCTION,
                        "MySQL client returned a row shorter than its column list",
                    ))
                },
                |cell| convert(row, cell),
            )
        })
        .collect()
}

/// Convert one result column to a typed Polars column, refusing the first unrepresentable value.
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "every mapped type must choose its Polars constructor explicitly"
    )
)]
fn mysql_column_to_polars(
    context: MysqlCellContext<'_>,
    rows: &[Vec<MysqlCell>],
    index: usize,
) -> RegistryResult<polars::prelude::Column> {
    use polars::prelude::{IntoColumn, NamedFrom, Series, TimeUnit, TimeZone};

    debug_assert!(!context.column.name.is_empty());
    debug_assert!(!context.owner.is_empty());
    let name = context.column.name.as_str().into();
    let series = match context.mapped {
        MysqlMappedType::Int64 => Series::new(name, mysql_cells(rows, index, |row, cell| context.int64(row, cell))?),
        MysqlMappedType::UInt64 => Series::new(name, mysql_cells(rows, index, |row, cell| context.uint64(row, cell))?),
        MysqlMappedType::Boolean => Series::new(name, mysql_cells(rows, index, |row, cell| context.boolean(row, cell))?),
        MysqlMappedType::Float64 => Series::new(name, mysql_cells(rows, index, |row, cell| context.float64(row, cell))?),
        MysqlMappedType::Utf8 => Series::new(name, mysql_cells(rows, index, |row, cell| context.utf8(row, cell))?),
        MysqlMappedType::Binary => Series::new(name, mysql_cells(rows, index, |row, cell| context.binary(row, cell))?),
        MysqlMappedType::Date => {
            Series::new(name, mysql_cells(rows, index, |row, cell| context.date(row, cell))?).into_date()
        }
        MysqlMappedType::DateTime => {
            Series::new(name, mysql_cells(rows, index, |row, cell| context.datetime(row, cell))?)
                .into_datetime(TimeUnit::Microseconds, None)
        }
        MysqlMappedType::DateTimeUtc => {
            Series::new(name, mysql_cells(rows, index, |row, cell| context.datetime(row, cell))?)
                .into_datetime(TimeUnit::Microseconds, Some(TimeZone::UTC))
        }
    };
    Ok(series.into_column())
}
