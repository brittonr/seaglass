//! Owned value construction from static sample facts.

pub fn customer_sample_columns() -> super::CustomerSampleColumns {
    super::CustomerSampleColumns {
        customer_ids: (super::CUSTOMER_ID_START..super::CUSTOMER_ID_END_EXCLUSIVE).collect(),
        names: super::customer::CUSTOMER_NAMES.to_vec(),
        ages: super::customer::SAMPLE_AGES.to_vec(),
        cities: super::customer::SAMPLE_CITIES.to_vec(),
        salaries: super::customer::SAMPLE_SALARIES.to_vec(),
        departments: (0..super::FULL_SAMPLE_ROW_COUNT)
            .map(|index| super::customer::DEPARTMENT_NAMES[index % super::DEPARTMENT_COUNT])
            .collect(),
        start_dates: super::customer::SAMPLE_START_DATES.to_vec(),
        active_flags: super::customer::SAMPLE_ACTIVE_FLAGS.to_vec(),
    }
}

pub fn small_sample_columns() -> super::SmallSampleColumns {
    super::SmallSampleColumns {
        ids: super::customer::SMALL_SAMPLE_IDS.to_vec(),
        names: super::customer::SMALL_SAMPLE_NAMES.to_vec(),
        scores: super::customer::SMALL_SAMPLE_SCORES.to_vec(),
        grades: super::customer::SMALL_SAMPLE_GRADES.to_vec(),
        passed: super::customer::SMALL_SAMPLE_PASSED.to_vec(),
    }
}

pub fn empty_sample_columns() -> super::EmptySampleColumns {
    super::EmptySampleColumns {
        text_values: Vec::new(),
        integer_values: Vec::new(),
        decimal_values: Vec::new(),
    }
}

pub fn true_e2e_demo_columns() -> super::TrueE2eDemoColumns {
    super::TrueE2eDemoColumns {
        customer_ids: super::demo::TRUE_E2E_DEMO_CUSTOMER_IDS.to_vec(),
        names: super::demo::TRUE_E2E_DEMO_NAMES.to_vec(),
        emails: super::demo::TRUE_E2E_DEMO_EMAILS.to_vec(),
        statuses: super::demo::TRUE_E2E_DEMO_STATUSES.to_vec(),
        regions: super::demo::TRUE_E2E_DEMO_REGIONS.to_vec(),
        notes: super::demo::TRUE_E2E_DEMO_NOTES.to_vec(),
    }
}

pub fn true_e2e_demo_story() -> super::TrueE2eDemoStory {
    super::TrueE2eDemoStory {
        input_label: super::demo::TRUE_E2E_DEMO_STORY_INPUT_LABEL,
        output_label: super::demo::TRUE_E2E_DEMO_STORY_OUTPUT_LABEL,
        input_rows: super::TRUE_E2E_DEMO_ROW_COUNT,
        expected_output_rows: super::TRUE_E2E_DEMO_ROW_COUNT,
        preview_budget: super::TRUE_E2E_DEMO_ROW_COUNT,
        highlights: vec![
            super::TrueE2eDemoStoryHighlight {
                field: super::NAME_COLUMN,
                before: super::demo::TRUE_E2E_DEMO_STORY_NAME_BEFORE,
                after: super::demo::TRUE_E2E_DEMO_STORY_NAME_AFTER,
                explanation: super::demo::TRUE_E2E_DEMO_STORY_NAME_EXPLANATION,
            },
            super::TrueE2eDemoStoryHighlight {
                field: super::EMAIL_COLUMN,
                before: super::demo::TRUE_E2E_DEMO_STORY_EMAIL_BEFORE,
                after: super::demo::TRUE_E2E_DEMO_STORY_EMAIL_AFTER,
                explanation: super::demo::TRUE_E2E_DEMO_STORY_EMAIL_EXPLANATION,
            },
            super::TrueE2eDemoStoryHighlight {
                field: super::STATUS_COLUMN,
                before: super::demo::TRUE_E2E_DEMO_STORY_STATUS_BEFORE,
                after: super::demo::TRUE_E2E_DEMO_STORY_STATUS_AFTER,
                explanation: super::demo::TRUE_E2E_DEMO_STORY_STATUS_EXPLANATION,
            },
        ],
        validation_callout: super::TrueE2eDemoValidationCallout {
            title: super::demo::TRUE_E2E_DEMO_STORY_VALIDATION_TITLE,
            field: super::STATUS_COLUMN,
            message: super::demo::TRUE_E2E_DEMO_STORY_VALIDATION_MESSAGE,
        },
    }
}

pub fn true_e2e_demo_validations() -> Vec<super::SampleValidationFact> {
    vec![super::SampleValidationFact {
        name: "Demo inactive-status handoff",
        condition: "status = 'active'",
        error_message: "Inactive customer remains as the intentional demo validation moment",
        description: "Creates one local-fixture validation issue so operators can see evidence",
        tags: &["demo", "data-quality"],
        color: Some("#FFA500"),
        index: super::TRUE_E2E_DEMO_STATUS_ACTIVE_INDEX,
    }]
}

pub fn hardcoded_validations() -> Vec<super::SampleValidationFact> {
    vec![
        super::SampleValidationFact {
            name: "Age Range Check",
            condition: "age >= 0 AND age <= 120",
            error_message: "Age must be between 0 and 120",
            description: "Ensures age is within a reasonable range",
            tags: &["range"],
            color: None,
            index: super::AGE_RANGE_INDEX,
        },
        super::SampleValidationFact {
            name: "Salary Validation",
            condition: "salary > 0",
            error_message: "Salary must be positive",
            description: "Ensures salary is a positive value",
            tags: &["financial", "data-quality"],
            color: None,
            index: super::SALARY_VALIDATION_INDEX,
        },
        super::SampleValidationFact {
            name: "Department Check",
            condition: "department = 'Engineering' OR department = 'Marketing' OR department = 'Sales' OR department = 'HR' OR department = 'Finance'",
            error_message: "Department must be one of the valid departments",
            description: "Validates department is in the allowed list",
            tags: &["format"],
            color: None,
            index: super::DEPARTMENT_CHECK_INDEX,
        },
        super::SampleValidationFact {
            name: "Start Date Check",
            condition: "start_date <= '2025-01-01'",
            error_message: "Start date cannot be in the future",
            description: "Ensures start date is not after Jan 1, 2025",
            tags: &["timeliness"],
            color: Some("#32CD32"),
            index: super::START_DATE_CHECK_INDEX,
        },
        super::SampleValidationFact {
            name: "Department Size Check",
            condition: "COUNT(*) GROUP BY department >= 15",
            error_message: "Department {department} has fewer than 15 employees",
            description: "Ensures departments meet minimum staffing requirements",
            tags: &["aggregate"],
            color: Some("#4169E1"),
            index: super::DEPARTMENT_SIZE_CHECK_INDEX,
        },
        super::SampleValidationFact {
            name: "Average Salary by Department",
            condition: "AVG(salary) GROUP BY department >= 100000",
            error_message: "Department {department} average salary is below $100,000",
            description: "Monitors average compensation by department",
            tags: &["aggregate", "financial"],
            color: None,
            index: super::AVERAGE_SALARY_INDEX,
        },
        super::SampleValidationFact {
            name: "Max Salary Check",
            condition: "MAX(salary) GROUP BY department <= 150000",
            error_message: "Department {department} has salaries exceeding $150,000",
            description: "Ensures no excessive salaries within departments",
            tags: &["aggregate", "budget"],
            color: Some("#4ECDC4"),
            index: super::MAX_SALARY_INDEX,
        },
    ]
}
