/// Performance characteristics.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PerformanceHints {
    pub complexity: ComputationalComplexity,
    pub parallel_safe: bool,
    pub cache_friendly: bool,
    pub execution_time: ExecutionTimeCategory,
    pub io_bound: bool,
}

impl Default for PerformanceHints {
    fn default() -> Self {
        Self {
            complexity: ComputationalComplexity::Linear,
            parallel_safe: true,
            cache_friendly: true,
            execution_time: ExecutionTimeCategory::Fast,
            io_bound: false,
        }
    }
}

impl PerformanceHints {
    pub fn fast_simple() -> Self {
        Self {
            complexity: ComputationalComplexity::Linear,
            parallel_safe: true,
            cache_friendly: true,
            execution_time: ExecutionTimeCategory::VeryFast,
            io_bound: false,
        }
    }

    pub fn moderate_complex() -> Self {
        Self {
            complexity: ComputationalComplexity::Linear,
            parallel_safe: true,
            cache_friendly: false,
            execution_time: ExecutionTimeCategory::Moderate,
            io_bound: false,
        }
    }

    pub fn expensive() -> Self {
        Self {
            complexity: ComputationalComplexity::LinearLogarithmic,
            parallel_safe: false,
            cache_friendly: true,
            execution_time: ExecutionTimeCategory::Slow,
            io_bound: false,
        }
    }

    pub fn math_operation() -> Self {
        Self {
            complexity: ComputationalComplexity::Linear,
            parallel_safe: true,
            cache_friendly: true,
            execution_time: ExecutionTimeCategory::Fast,
            io_bound: false,
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Default)]
pub enum ComputationalComplexity {
    #[default]
    Constant,
    Logarithmic,
    Linear,
    LinearLogarithmic,
    Quadratic,
    Expensive,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Default)]
pub enum ExecutionTimeCategory {
    #[default]
    VeryFast,
    Fast,
    Moderate,
    Slow,
    VerySlow,
}

/// Memory usage characteristics.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct MemoryHints {
    pub base_overhead_per_row: u32,
    pub temporary_overhead_factor: f64,
    pub streaming_friendly: bool,
    pub memory_pressure: MemoryPressure,
    pub cache_intermediate: bool,
}

impl Default for MemoryHints {
    fn default() -> Self {
        Self {
            base_overhead_per_row: 8,
            temporary_overhead_factor: 1.0,
            streaming_friendly: true,
            memory_pressure: MemoryPressure::Low,
            cache_intermediate: false,
        }
    }
}

impl MemoryHints {
    pub fn low_memory() -> Self {
        Self {
            base_overhead_per_row: 4,
            temporary_overhead_factor: 1.0,
            streaming_friendly: true,
            memory_pressure: MemoryPressure::Low,
            cache_intermediate: false,
        }
    }

    pub fn moderate_memory() -> Self {
        Self {
            base_overhead_per_row: 16,
            temporary_overhead_factor: 1.5,
            streaming_friendly: true,
            memory_pressure: MemoryPressure::Moderate,
            cache_intermediate: true,
        }
    }

    pub fn high_memory() -> Self {
        Self {
            base_overhead_per_row: 64,
            temporary_overhead_factor: 2.0,
            streaming_friendly: false,
            memory_pressure: MemoryPressure::High,
            cache_intermediate: false,
        }
    }

    pub fn regex_memory() -> Self {
        Self {
            base_overhead_per_row: 64,
            temporary_overhead_factor: 1.8,
            streaming_friendly: true,
            memory_pressure: MemoryPressure::Moderate,
            cache_intermediate: false,
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Default)]
pub enum MemoryPressure {
    #[default]
    Low,
    Moderate,
    High,
    Critical,
}
