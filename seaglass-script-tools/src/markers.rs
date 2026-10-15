#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("missing marker {marker:?}")]
    Missing { marker: String },
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn require(text: &str, markers: &[&str]) -> Result<()> {
    for marker in markers {
        if !text.contains(marker) {
            return Err(Error::Missing {
                marker: (*marker).to_string(),
            });
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_present() {
        require("alpha\nbeta\ngamma", &["alpha", "gamma"]).expect("markers");
    }

    #[test]
    fn rejects_missing_marker() {
        let error = require("alpha", &["beta"]).expect_err("missing marker");

        assert!(error.to_string().contains("beta"));
    }
}
