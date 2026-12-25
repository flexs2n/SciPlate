use serde::{Deserialize, Serialize};

use crate::units::{PointMm, RectMm};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConjugateKind {
    Fluorophore,
    DrugPayload,
    Biotin,
    Enzyme,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AntibodyConjugate {
    pub kind: ConjugateKind,
    pub label: String,
    pub color: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AntibodyNode {
    pub id: String,
    pub label: String,
    pub position: PointMm,
    pub rotation_rad: f64,
    pub scale: f64,
    pub fab_left_color: String,
    pub fab_right_color: String,
    pub fc_color: String,
    pub hinge_color: String,
    pub stroke_color: String,
    pub fab_left_label: Option<String>,
    pub fab_right_label: Option<String>,
    pub fc_label: Option<String>,
    pub conjugate: Option<AntibodyConjugate>,
}

impl AntibodyNode {
    pub fn default_igg(id: impl Into<String>, position: PointMm) -> Self {
        Self {
            id: id.into(),
            label: "IgG Antibody".to_string(),
            position,
            rotation_rad: 0.0,
            scale: 1.0,
            fab_left_color: "#2A9D8F".to_string(),
            fab_right_color: "#2A9D8F".to_string(),
            fc_color: "#457B9D".to_string(),
            hinge_color: "#E9C46A".to_string(),
            stroke_color: "#1D3557".to_string(),
            fab_left_label: Some("Fab".to_string()),
            fab_right_label: Some("Fab".to_string()),
            fc_label: Some("Fc".to_string()),
            conjugate: Some(AntibodyConjugate {
                kind: ConjugateKind::Fluorophore,
                label: "AF488".to_string(),
                color: "#E76F51".to_string(),
            }),
        }
    }

    pub fn bounding_box(&self) -> RectMm {
        let w = 18.0 * self.scale;
        let h = 20.0 * self.scale;
        RectMm::new(
            self.position.x - w * 0.5,
            self.position.y - h * 0.5,
            w,
            h,
        )
    }

    pub fn generate_geometry(&self) -> AntibodyGeometry {
        let s = self.scale;
        let capsules = vec![
            AntibodyCapsule {
                part: "fc_left".to_string(),
                x: -1.4 * s,
                y: 0.8 * s,
                width: 2.2 * s,
                height: 7.4 * s,
                angle_rad: 0.0,
                color: self.fc_color.clone(),
            },
            AntibodyCapsule {
                part: "fc_right".to_string(),
                x: 1.4 * s,
                y: 0.8 * s,
                width: 2.2 * s,
                height: 7.4 * s,
                angle_rad: 0.0,
                color: self.fc_color.clone(),
            },
            AntibodyCapsule {
                part: "fab_left_heavy".to_string(),
                x: -4.2 * s,
                y: -4.0 * s,
                width: 2.1 * s,
                height: 7.2 * s,
                angle_rad: -0.62,
                color: self.fab_left_color.clone(),
            },
            AntibodyCapsule {
                part: "fab_left_light".to_string(),
                x: -6.2 * s,
                y: -2.8 * s,
                width: 1.8 * s,
                height: 5.4 * s,
                angle_rad: -0.62,
                color: self.fab_left_color.clone(),
            },
            AntibodyCapsule {
                part: "fab_right_heavy".to_string(),
                x: 4.2 * s,
                y: -4.0 * s,
                width: 2.1 * s,
                height: 7.2 * s,
                angle_rad: 0.62,
                color: self.fab_right_color.clone(),
            },
            AntibodyCapsule {
                part: "fab_right_light".to_string(),
                x: 6.2 * s,
                y: -2.8 * s,
                width: 1.8 * s,
                height: 5.4 * s,
                angle_rad: 0.62,
                color: self.fab_right_color.clone(),
            },
        ];

        let hinge_bars = vec![
            (PointMm::new(-1.8 * s, 0.2 * s), PointMm::new(1.8 * s, 0.2 * s)),
            (PointMm::new(-1.8 * s, 1.4 * s), PointMm::new(1.8 * s, 1.4 * s)),
        ];

        let conjugate_anchor = self
            .conjugate
            .as_ref()
            .map(|_| PointMm::new(0.0, 9.2 * s));

        AntibodyGeometry {
            capsules,
            hinge_bars,
            conjugate_anchor,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AntibodyCapsule {
    pub part: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub angle_rad: f64,
    pub color: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AntibodyGeometry {
    pub capsules: Vec<AntibodyCapsule>,
    pub hinge_bars: Vec<(PointMm, PointMm)>,
    pub conjugate_anchor: Option<PointMm>,
}
