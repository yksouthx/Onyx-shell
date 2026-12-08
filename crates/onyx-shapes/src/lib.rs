use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShapeKind {
    Circle,
    Square,
    RoundedRectangle,
    Capsule,
    Pentagon,
    Hexagon,
    Clover,
    Flower,
    Cookie9,
    SoftBurst,
    Blob,
}

impl ShapeKind {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "circle" => Some(Self::Circle),
            "square" => Some(Self::Square),
            "rounded_rectangle" => Some(Self::RoundedRectangle),
            "capsule" => Some(Self::Capsule),
            "pentagon" => Some(Self::Pentagon),
            "hexagon" => Some(Self::Hexagon),
            "clover" => Some(Self::Clover),
            "flower" => Some(Self::Flower),
            "cookie9" => Some(Self::Cookie9),
            "soft_burst" => Some(Self::SoftBurst),
            "blob" => Some(Self::Blob),
            _ => None,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Circle => "circle",
            Self::Square => "square",
            Self::RoundedRectangle => "rounded_rectangle",
            Self::Capsule => "capsule",
            Self::Pentagon => "pentagon",
            Self::Hexagon => "hexagon",
            Self::Clover => "clover",
            Self::Flower => "flower",
            Self::Cookie9 => "cookie9",
            Self::SoftBurst => "soft_burst",
            Self::Blob => "blob",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ShapeStyle {
    pub radius: f32,
    pub roundness: f32,
    pub rotation: f32,
    pub scale: f32,
    pub opacity: f32,
}

impl Default for ShapeStyle {
    fn default() -> Self {
        Self {
            radius: 16.0,
            roundness: 0.5,
            rotation: 0.0,
            scale: 1.0,
            opacity: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ShapeTransition {
    pub progress: f32,
}

impl ShapeTransition {
    pub fn interpolate(from: ShapeStyle, to: ShapeStyle, progress: f32) -> ShapeStyle {
        let progress = progress.clamp(0.0, 1.0);
        let mix = |a: f32, b: f32| a + (b - a) * progress;
        ShapeStyle {
            radius: mix(from.radius, to.radius),
            roundness: mix(from.roundness, to.roundness),
            rotation: mix(from.rotation, to.rotation),
            scale: mix(from.scale, to.scale),
            opacity: mix(from.opacity, to.opacity),
        }
    }
}

pub fn svg_path(kind: ShapeKind, size: f32) -> String {
    let s = size.max(1.0);
    match kind {
        ShapeKind::Circle | ShapeKind::Capsule => {
            let half = s * 0.5;
            format!("M {half} 0 A {half} {half} 0 1 1 {half} {s} A {half} {half} 0 1 1 {half} 0 Z")
        }
        ShapeKind::Square => format!("M 0 0 H {s} V {s} H 0 Z"),
        ShapeKind::RoundedRectangle => {
            let radius = s * 0.15;
            format!(
                "M {radius} 0 H {} Q {s} 0 {s} {radius} V {} Q {s} {s} {} {s} H {radius} Q 0 {s} 0 {} V {radius} Q 0 0 {radius} 0 Z",
                s - radius,
                s - radius,
                s - radius,
                s - radius
            )
        }
        ShapeKind::Pentagon => format!(
            "M {} 0 L {} {} L {} {} L {} {} L {} {} Z",
            s * 0.5,
            s,
            s * 0.38,
            s * 0.81,
            s * 0.82,
            s * 0.19,
            s * 0.82,
            s * 0.19,
            s * 0.38
        ),
        ShapeKind::Hexagon => format!(
            "M {} {s} L {} {s} L {s} {} L {} 0 L {} 0 L 0 {} Z",
            s * 0.25,
            s * 0.75,
            s * 0.5,
            s * 0.75,
            s * 0.25,
            s * 0.5
        ),
        ShapeKind::Clover => format!(
            "M {} {s} C {} {s} {} {} {} {} C {} {} {} {s} {} {s} Z",
            s * 0.5,
            s * 0.1,
            s * 0.1,
            s * 0.1,
            s * 0.5,
            s * 0.5,
            s * 0.9,
            s * 0.1,
            s * 0.9,
            s * 0.5
        ),
        ShapeKind::Flower => format!(
            "M {} 0 C {s} {} {s} {} {} {s} C 0 {} 0 {} {} 0 Z",
            s * 0.5,
            s * 0.15,
            s * 0.85,
            s * 0.5,
            s * 0.85,
            s * 0.15,
            s * 0.5
        ),
        ShapeKind::Cookie9 => {
            let half = s * 0.5;
            let x90 = s * 0.9;
            let x82 = s * 0.82;
            let x66 = s * 0.66;
            let x42 = s * 0.42;
            let x26 = s * 0.26;
            let x16 = s * 0.16;
            let x04 = s * 0.04;
            let y40 = s * 0.4;
            let y62 = s * 0.62;
            let y82 = s * 0.82;
            let y84 = s * 0.84;
            let y70 = s * 0.7;
            let y28 = s * 0.28;
            let y16 = s * 0.16;
            format!(
                "M {half} 0 C {x90} 0 {s} {y40} {x82} {y62} C {x66} {y82} {x42} {s} {x16} {y84} C 0 {y70} {x04} {y28} {x26} {y16} C {} {} {x42} 0 {half} 0 Z",
                s * 0.34,
                s * 0.08
            )
        }
        ShapeKind::SoftBurst | ShapeKind::Blob => {
            let half = s * 0.5;
            let x90 = s * 0.9;
            let x75 = s * 0.75;
            let x25 = s * 0.25;
            let x10 = s * 0.1;
            let y10 = s * 0.1;
            let y40 = s * 0.4;
            let y70 = s * 0.7;
            format!(
                "M {half} 0 C {x90} {y10} {s} {y40} {x90} {y70} C {x75} {s} {x25} {s} {x10} {y70} C 0 {y40} {x10} {y10} {half} 0 Z"
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shape_registry_round_trips() {
        for shape in [ShapeKind::Circle, ShapeKind::Cookie9, ShapeKind::Blob] {
            assert_eq!(ShapeKind::parse(shape.id()), Some(shape));
        }
    }

    #[test]
    fn shape_style_interpolates() {
        let from = ShapeStyle::default();
        let to = ShapeStyle {
            radius: 32.0,
            ..ShapeStyle::default()
        };
        let midpoint = ShapeTransition::interpolate(from, to, 0.5);
        assert_eq!(midpoint.radius, 24.0);
    }

    #[test]
    fn svg_paths_are_not_empty() {
        assert!(!svg_path(ShapeKind::Cookie9, 128.0).is_empty());
    }

    #[test]
    fn every_shape_path_is_scaled_to_requested_size() {
        let shapes = [
            ShapeKind::Circle,
            ShapeKind::Square,
            ShapeKind::RoundedRectangle,
            ShapeKind::Capsule,
            ShapeKind::Pentagon,
            ShapeKind::Hexagon,
            ShapeKind::Clover,
            ShapeKind::Flower,
            ShapeKind::Cookie9,
            ShapeKind::SoftBurst,
            ShapeKind::Blob,
        ];
        for shape in shapes {
            let path = svg_path(shape, 128.0);
            assert!(path.ends_with('Z'), "{} path is not closed", shape.id());
            assert!(path.contains("128"), "{} path is not scaled", shape.id());
        }
    }
}
