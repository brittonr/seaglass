const CSV_HEADER_LINE_COUNT: usize = 1;

pub(in crate::synthetic::data::generator) type Row = Vec<(String, String)>;

pub(in crate::synthetic::data::generator) fn parse(
    content: &str,
) -> super::super::Result<Vec<Row>> {
    let mut lines = content.lines();
    let headers = parse_headers(lines.next().ok_or_else(|| super::error("CSV is empty"))?);
    let row_slots = content
        .lines()
        .count()
        .saturating_sub(CSV_HEADER_LINE_COUNT);
    let mut rows = Vec::with_capacity(row_slots);
    debug_assert!(rows.capacity() <= content.lines().count());
    debug_assert!(!headers.is_empty());

    for line in lines {
        let values = parse_values(line);
        if values.len() != headers.len() {
            return Err(super::error(format!(
                "CSV width mismatch: {} headers, {} values",
                headers.len(),
                values.len()
            )));
        }
        rows.push(build_row(&headers, &values));
    }
    Ok(rows)
}

fn parse_headers(header_line: &str) -> Vec<String> {
    let header_slots = header_line.split(',').count();
    let mut headers = Vec::with_capacity(header_slots);
    for header in header_line.split(',') {
        headers.push(header.to_string());
    }
    headers
}

fn parse_values(line: &str) -> Vec<&str> {
    let value_slots = line.split(',').count();
    let mut values = Vec::with_capacity(value_slots);
    for value in line.split(',') {
        values.push(value);
    }
    values
}

fn build_row(headers: &[String], values: &[&str]) -> Row {
    let mut row = Vec::with_capacity(headers.len());
    for (header, value) in headers.iter().zip(values.iter()) {
        row.push((header.clone(), (*value).to_string()));
    }
    row
}

pub(in crate::synthetic::data::generator) fn field<'a>(
    row: &'a [(String, String)],
    name: &str,
) -> super::super::Result<&'a str> {
    row.iter()
        .find_map(|(key, value)| (key == name).then_some(value.as_str()))
        .ok_or_else(|| super::error(format!("missing field {name}")))
}
