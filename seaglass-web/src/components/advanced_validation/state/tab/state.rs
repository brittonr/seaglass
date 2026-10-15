/// Tab navigation state for the advanced validation panel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    RuleBuilder,
    RuleLibrary,
    CrossPipeline,
    Templates,
}

impl Kind {
    pub fn all() -> Vec<Self> {
        vec![
            Self::RuleBuilder,
            Self::RuleLibrary,
            Self::CrossPipeline,
            Self::Templates,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::RuleBuilder => "Rule Builder",
            Self::RuleLibrary => "Rule Library",
            Self::CrossPipeline => "Cross-Pipeline",
            Self::Templates => "Templates",
        }
    }

    pub fn icon(&self) -> &'static str {
        match self {
            Self::RuleBuilder => "🛠️",
            Self::RuleLibrary => "📚",
            Self::CrossPipeline => "🔗",
            Self::Templates => "📋",
        }
    }
}

#[cfg(test)]
mod tests {
    const TAB_COUNT: usize = 4;

    #[test]
    fn all_lists_each_panel_tab() {
        let tabs = super::Kind::all();

        assert_eq!(tabs.len(), TAB_COUNT);
        assert!(tabs.contains(&super::Kind::RuleBuilder));
        assert!(tabs.contains(&super::Kind::RuleLibrary));
        assert!(tabs.contains(&super::Kind::CrossPipeline));
        assert!(tabs.contains(&super::Kind::Templates));
    }

    #[test]
    fn labels_reject_empty_values() {
        for tab in super::Kind::all() {
            assert!(!tab.label().is_empty());
        }
    }

    #[test]
    fn icons_reject_empty_values() {
        for tab in super::Kind::all() {
            assert!(!tab.icon().is_empty());
        }
    }
}
