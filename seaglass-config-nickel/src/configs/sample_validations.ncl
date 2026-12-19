# Source-of-truth sample validation rules for pipeline demos
# This file defines the sample validation rules that are created when
# initializing a pipeline with sample data. Generates Rust constants via codegen.

{
  validations = [
    {
      name = "Age Range Check",
      condition = "age >= 0 AND age <= 120",
      error_message = "Age must be between 0 and 120",
      description = "Ensures age is within a reasonable range",
      mode = "warn",
      tags = ["range"],
      index = 0,
    },
    {
      name = "Salary Validation",
      condition = "salary > 0",
      error_message = "Salary must be positive",
      description = "Ensures salary is a positive value",
      mode = "warn",
      tags = ["financial", "data-quality"],
      index = 1,
    },
    {
      name = "Department Check",
      condition = "department = 'Engineering' OR department = 'Marketing' OR department = 'Sales' OR department = 'HR' OR department = 'Finance'",
      error_message = "Department must be one of the valid departments",
      description = "Validates department is in the allowed list",
      mode = "warn",
      tags = ["format"],
      index = 2,
    },
    {
      name = "Start Date Check",
      condition = "start_date <= '2025-01-01'",
      error_message = "Start date cannot be in the future",
      description = "Ensures start date is not after Jan 1, 2025",
      mode = "warn",
      tags = ["timeliness"],
      color = "#32CD32",
      index = 3,
    },
    {
      name = "Department Size Check",
      condition = "COUNT(*) GROUP BY department >= 15",
      error_message = "Department {department} has fewer than 15 employees",
      description = "Ensures departments meet minimum staffing requirements",
      mode = "warn",
      tags = ["aggregate"],
      color = "#4169E1",
      index = 4,
    },
    {
      name = "Average Salary by Department",
      condition = "AVG(salary) GROUP BY department >= 100000",
      error_message = "Department {department} average salary is below $100,000",
      description = "Monitors average compensation by department",
      mode = "warn",
      tags = ["aggregate", "financial"],
      index = 5,
    },
    {
      name = "Max Salary Check",
      condition = "MAX(salary) GROUP BY department <= 150000",
      error_message = "Department {department} has salaries exceeding $150,000",
      description = "Ensures no excessive salaries within departments",
      mode = "warn",
      tags = ["aggregate", "budget"],
      color = "#4ECDC4",
      index = 6,
    },
  ],
}