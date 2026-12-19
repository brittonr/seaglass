#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Position {
    pub x: f32,
    pub y: f32,
}

impl Position {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::ambiguous_params,
            reason = "public Cartesian constructor preserves conventional x-then-y compatibility"
        )
    )]
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn distance_to(&self, other: &Self) -> f32 {
        let delta_x = self.x - other.x;
        let delta_y = self.y - other.y;
        libm::hypotf(delta_x, delta_y)
    }

    pub fn is_near(&self, other: &Self, threshold: f32) -> bool {
        self.distance_to(other) <= threshold
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::ambiguous_params,
            reason = "public Cartesian mutation preserves conventional delta-x then delta-y compatibility"
        )
    )]
    pub fn translate(&mut self, dx: f32, dy: f32) {
        self.x += dx;
        self.y += dy;
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::ambiguous_params,
            reason = "public Cartesian copy preserves conventional delta-x then delta-y compatibility"
        )
    )]
    pub fn translated(&self, dx: f32, dy: f32) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Position;

    const ORIGIN_X: f32 = 0.0;
    const ORIGIN_Y: f32 = 0.0;
    const OFFSET_X: f32 = 3.0;
    const OFFSET_Y: f32 = 4.0;
    const EXPECTED_DISTANCE: f32 = 5.0;
    const NEAR_THRESHOLD: f32 = 6.0;
    const FAR_THRESHOLD: f32 = 4.0;
    const TRANSLATE_X: f32 = 1.0;
    const TRANSLATE_Y: f32 = -2.0;
    const LARGE_FINITE_OFFSET: f32 = 1.0e20;
    const LARGE_NEAR_THRESHOLD: f32 = 2.0e20;
    const LARGE_FAR_THRESHOLD: f32 = 5.0e19;

    #[test]
    fn position_distance_and_translation_are_deterministic() {
        let origin = Position::new(ORIGIN_X, ORIGIN_Y);
        let offset = Position::new(OFFSET_X, OFFSET_Y);

        assert_eq!(origin.distance_to(&offset), EXPECTED_DISTANCE);
        assert!(origin.is_near(&offset, NEAR_THRESHOLD));
        assert!(!origin.is_near(&offset, FAR_THRESHOLD));
        assert_eq!(
            offset.translated(TRANSLATE_X, TRANSLATE_Y),
            Position::new(OFFSET_X + TRANSLATE_X, OFFSET_Y + TRANSLATE_Y)
        );
    }

    #[test]
    fn finite_coordinates_do_not_overflow_distance_squared() {
        let origin = Position::new(ORIGIN_X, ORIGIN_Y);
        let far = Position::new(LARGE_FINITE_OFFSET, ORIGIN_Y);

        assert_eq!(origin.distance_to(&far), LARGE_FINITE_OFFSET);
        assert!(origin.is_near(&far, LARGE_NEAR_THRESHOLD));
        assert!(!origin.is_near(&far, LARGE_FAR_THRESHOLD));
    }

    #[test]
    fn invalid_position_json_is_rejected() {
        let invalid_json = r#"{"x":"not-a-number","y":0.0}"#;

        let parsed = serde_json::from_str::<Position>(invalid_json);

        assert!(parsed.is_err());
    }
}
