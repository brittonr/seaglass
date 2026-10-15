//! Position calculation utilities for node layout.
//!
//! Durable `Position` lives in `seaglass-kernel`; layout-only helpers stay in
//! this std-backed shell crate.

pub use seaglass_kernel::editor::Position;

/// Maximum number of rings to search outward when finding a free position.
const MAX_SEARCH_RINGS: i32 = 100;
/// Number of directional attempts per ring in the spiral search pattern.
const SPIRAL_SEARCH_DIRECTIONS: i32 = 8;

/// Layout algorithm for positioning nodes.
pub struct PositionCalculator {
    /// Minimum spacing between nodes.
    pub min_spacing: f32,
    /// Starting position for new nodes.
    pub start_position: Position,
    /// Current positions of existing nodes.
    pub existing_positions: Vec<Position>,
}

impl PositionCalculator {
    /// Create a new position calculator.
    pub fn new(min_spacing: f32, start_position: Position) -> Self {
        Self {
            min_spacing,
            start_position,
            existing_positions: Vec::new(),
        }
    }

    /// Add an existing position to track.
    pub fn add_existing_position(&mut self, position: Position) {
        self.existing_positions.push(position);
    }

    /// Calculate the next free position for a new node.
    pub fn calculate_next_position(&self) -> Position {
        let spacing = self.min_spacing;
        let start_x = self.start_position.x;
        let start_y = self.start_position.y;
        let is_position_free = |position: Position| -> bool {
            !self
                .existing_positions
                .iter()
                .any(|existing| position.distance_to(existing) < spacing)
        };

        let default_position = Position::new(start_x, start_y);
        if is_position_free(default_position) {
            return default_position;
        }

        for ring in 1..=MAX_SEARCH_RINGS {
            for direction_offset in 0..SPIRAL_SEARCH_DIRECTIONS {
                for x_multiplier in [-1, 0, 1] {
                    for y_multiplier in [-1, 0, 1] {
                        if x_multiplier == 0 && y_multiplier == 0 {
                            continue;
                        }
                        let candidate_position = Position::new(
                            start_x + (spacing * (direction_offset * x_multiplier) as f32),
                            start_y + (spacing * (ring * y_multiplier) as f32),
                        );
                        if is_position_free(candidate_position) {
                            return candidate_position;
                        }
                        let rotated_position = Position::new(
                            start_x + (spacing * (ring * x_multiplier) as f32),
                            start_y + (spacing * (direction_offset * y_multiplier) as f32),
                        );
                        if is_position_free(rotated_position) {
                            return rotated_position;
                        }
                    }
                }
            }
        }

        Position::new(start_x + (MAX_SEARCH_RINGS as f32 * spacing), start_y)
    }

    /// Calculate positions for multiple nodes using a grid layout.
    pub fn calculate_grid_positions(&self, count: u32, columns: u32) -> Vec<Position> {
        debug_assert!(columns > 0, "columns must be > 0, got 0");
        if columns == 0 || count == 0 {
            return Vec::new();
        }

        let position_count = match usize::try_from(count) {
            Ok(value) => value,
            Err(_) => usize::MAX,
        };
        let mut positions = Vec::with_capacity(position_count);
        for index in 0..count {
            let row = index / columns;
            let column = index % columns;
            let grid_x = self.start_position.x + (column as f32 * self.min_spacing);
            let grid_y = self.start_position.y + (row as f32 * self.min_spacing);
            positions.push(Position::new(grid_x, grid_y));
        }
        debug_assert_eq!(positions.len(), position_count);
        positions
    }

    /// Calculate positions for nodes in a circular layout.
    pub fn calculate_circular_positions(&self, count: u32, radius: f32) -> Vec<Position> {
        let position_count = match usize::try_from(count) {
            Ok(value) => value,
            Err(_) => usize::MAX,
        };
        let mut positions = Vec::with_capacity(position_count);
        if count == 0 {
            return positions;
        }
        if count == 1 {
            positions.push(self.start_position);
            return positions;
        }

        let angle_step = 2.0 * std::f32::consts::PI / count as f32;
        for index in 0..count {
            let angle = index as f32 * angle_step;
            let x_coordinate = self.start_position.x + radius * angle.cos();
            let y_coordinate = self.start_position.y + radius * angle.sin();
            positions.push(Position::new(x_coordinate, y_coordinate));
        }
        positions
    }
}

#[cfg(test)]
mod tests {
    use super::Position;

    const POSITION_X: f32 = 12.5;
    const POSITION_Y: f32 = -8.25;

    #[test]
    fn pipeline_position_facade_matches_kernel_owner() {
        let owner_position = seaglass_kernel::editor::Position::new(POSITION_X, POSITION_Y);
        let facade_position = Position::new(POSITION_X, POSITION_Y);

        assert_eq!(facade_position, owner_position);
    }

    #[test]
    fn pipeline_position_facade_preserves_json_shape() {
        let position = Position::new(POSITION_X, POSITION_Y);

        let json = serde_json::to_string(&position).expect("serialize position");
        let parsed: seaglass_kernel::editor::Position =
            serde_json::from_str(&json).expect("deserialize owner position");

        assert_eq!(parsed, position);
    }

    #[test]
    fn pipeline_position_facade_rejects_missing_coordinate() {
        let missing_y_json = r#"{"x":12.5}"#;

        let parsed = serde_json::from_str::<Position>(missing_y_json);

        assert!(parsed.is_err());
    }
}
