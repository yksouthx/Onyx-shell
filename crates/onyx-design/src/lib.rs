use serde::{Deserialize, Serialize};

pub const SURFACE: [u8; 3] = [18, 22, 30];
pub const TEXT_PRIMARY: [u8; 3] = [243, 246, 251];
pub const TEXT_SECONDARY: [u8; 3] = [183, 193, 208];
pub const RADIUS_SM: u32 = 4;
pub const RADIUS_MD: u32 = 8;
pub const RADIUS_LG: u32 = 12;
pub const SPACE_1: u32 = 4;
pub const SPACE_2: u32 = 8;
pub const SPACE_3: u32 = 12;
pub const SPACE_4: u32 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Theme {
    ClassicMono,
    Ruby,
    Purple,
    Creamy,
}

impl Theme {
    pub fn all() -> &'static [Theme] {
        &[Self::ClassicMono, Self::Ruby, Self::Purple, Self::Creamy]
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::ClassicMono => "classic-mono",
            Self::Ruby => "ruby",
            Self::Purple => "purple",
            Self::Creamy => "creamy",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "classic-mono" => Some(Self::ClassicMono),
            "ruby" => Some(Self::Ruby),
            "purple" => Some(Self::Purple),
            "creamy" => Some(Self::Creamy),
            _ => None,
        }
    }

    pub fn accent(self) -> [u8; 3] {
        match self {
            Self::ClassicMono => [180, 180, 180],
            Self::Ruby => [230, 120, 130],
            Self::Purple => [170, 130, 255],
            Self::Creamy => [220, 200, 160],
        }
    }

    pub fn contrast_ratio(self) -> f64 {
        contrast_ratio(TEXT_PRIMARY, self.accent())
    }
}

fn linear_channel(channel: u8) -> f64 {
    let channel = channel as f64 / 255.0;
    if channel <= 0.04045 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

fn luminance(rgb: [u8; 3]) -> f64 {
    0.2126 * linear_channel(rgb[0])
        + 0.7152 * linear_channel(rgb[1])
        + 0.0722 * linear_channel(rgb[2])
}

pub fn contrast_ratio(foreground: [u8; 3], background: [u8; 3]) -> f64 {
    let lighter = luminance(foreground).max(luminance(background));
    let darker = luminance(foreground).min(luminance(background));
    (lighter + 0.05) / (darker + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn themes_round_trip_and_have_distinct_accents() {
        let mut accents = Vec::new();
        for theme in Theme::all() {
            assert_eq!(Theme::parse(theme.id()), Some(*theme));
            accents.push(theme.accent());
            assert!(theme.contrast_ratio() > 1.0);
        }
        assert_eq!(accents.len(), 4);
        accents.sort();
        accents.dedup();
        assert_eq!(accents.len(), 4);
    }

    #[test]
    fn contrast_ratio_is_symmetric() {
        assert_eq!(
            contrast_ratio([0, 0, 0], [255, 255, 255]),
            contrast_ratio([255, 255, 255], [0, 0, 0])
        );
    }
}
