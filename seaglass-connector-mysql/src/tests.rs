#[cfg(test)]
mod tests {
    use super::*;

    include!("tests/support.rs");
    include!("tests/calendar.rs");
    include!("tests/source.rs");
    include!("tests/sourcedenial.rs");
    include!("tests/sink.rs");
    include!("tests/sinkdenial.rs");
    include!("tests/adapter.rs");
    include!("tests/live.rs");
}
