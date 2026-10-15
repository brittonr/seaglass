use super::*;

pub(super) struct TestLookup<'a> {
    pub(super) content: &'a str,
    pub(super) name: &'a str,
}

pub(super) fn validate(repo_root: &std::path::Path) -> Result<()> {
    let interaction = read_source(repo_root, INTERACTION_TESTS_PATH)?;
    let visual = read_source(repo_root, VISUAL_TESTS_PATH)?;
    for required in required_tests() {
        let content = if required.path == INTERACTION_TESTS_PATH {
            &interaction
        } else {
            &visual
        };
        if !contains_test_fn(TestLookup {
            content,
            name: required.name,
        }) {
            return Err(Error::MissingRequiredTest {
                path: required.path.to_string(),
                name: required.name,
            });
        }
    }
    Ok(())
}

fn read_source(repo_root: &std::path::Path, relative: &str) -> Result<String> {
    let path = repo_root.join(relative);
    let root = std::fs::read_to_string(&path).map_err(|source| Error::ReadFile {
        path: relative.to_string(),
        source,
    })?;
    let includes = root
        .lines()
        .filter_map(|line| {
            line.trim()
                .strip_prefix("include!(\"")?
                .strip_suffix("\");")
        })
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let mut combined = root;
    for included in includes {
        let include_path = path.parent().expect("test source has parent").join(included);
        let source = std::fs::read_to_string(&include_path).map_err(|source| Error::ReadFile {
            path: include_path.display().to_string(),
            source,
        })?;
        combined.push('\n');
        combined.push_str(&source);
    }
    Ok(combined)
}

pub(super) fn contains_test_fn(lookup: TestLookup<'_>) -> bool {
    lookup.content.contains(&format!("fn {}", lookup.name))
}
