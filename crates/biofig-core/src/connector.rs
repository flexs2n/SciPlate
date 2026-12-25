use serde::{Deserialize, Serialize};

use crate::schema::BiofigDocument;
use crate::units::{PointMm, RectMm, Vec2Mm};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "port_kind", rename_all = "snake_case")]
pub enum AnchorPort {
    Auto,
    Top,
    TopRight,
    Right,
    BottomRight,
    Bottom,
    BottomLeft,
    Left,
    TopLeft,
    Perimeter { t: f64 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "endpoint_kind", rename_all = "snake_case")]
pub enum ConnectorEndpoint {
    Node { node_id: String, port: AnchorPort },
    Free { point: PointMm },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoutingMode {
    Straight,
    Orthogonal,
    CubicBezier,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArrowheadKind {
    None,
    ActivationArrow,
    InhibitionTBar,
    OpenArrow,
    CircleDot,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "badge_kind", rename_all = "snake_case")]
pub enum PtmBadge {
    Phosphorylation,
    Ubiquitination,
    Acetylation,
    Methylation,
    Custom { text: String },
}

impl PtmBadge {
    pub fn symbol(&self) -> &str {
        match self {
            Self::Phosphorylation => "P",
            Self::Ubiquitination => "Ub",
            Self::Acetylation => "Ac",
            Self::Methylation => "Me",
            Self::Custom { text } => text.as_str(),
        }
    }

    pub fn fill_color(&self) -> &'static str {
        match self {
            Self::Phosphorylation => "#E9C46A",
            Self::Ubiquitination => "#2A9D8F",
            Self::Acetylation => "#E76F51",
            Self::Methylation => "#6D597A",
            Self::Custom { .. } => "#457B9D",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConnectorStyle {
    pub stroke_color: String,
    pub stroke_width_mm: f64,
    pub dashed: bool,
    pub end_padding_mm: f64,
    pub start_arrow: ArrowheadKind,
    pub end_arrow: ArrowheadKind,
    pub badge: Option<PtmBadge>,
    pub label: Option<String>,
}

impl Default for ConnectorStyle {
    fn default() -> Self {
        Self {
            stroke_color: "#1D3557".to_string(),
            stroke_width_mm: 0.45,
            dashed: false,
            end_padding_mm: 1.6,
            start_arrow: ArrowheadKind::None,
            end_arrow: ArrowheadKind::ActivationArrow,
            badge: None,
            label: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConnectorNode {
    pub id: String,
    pub source: ConnectorEndpoint,
    pub target: ConnectorEndpoint,
    pub routing: RoutingMode,
    pub style: ConnectorStyle,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoutedConnector {
    pub start: PointMm,
    pub end: PointMm,
    pub start_dir: Vec2Mm,
    pub end_dir: Vec2Mm,
    pub midpoint: PointMm,
    pub points: Vec<PointMm>,
    pub is_cubic: bool,
}

pub fn port_position_and_normal(bounds: RectMm, port: AnchorPort, peer: PointMm) -> (PointMm, Vec2Mm) {
    let cx = bounds.x + bounds.width * 0.5;
    let cy = bounds.y + bounds.height * 0.5;
    let right = bounds.x + bounds.width;
    let bottom = bounds.y + bounds.height;

    match port {
        AnchorPort::Auto => {
            let candidates = [
                AnchorPort::Top,
                AnchorPort::TopRight,
                AnchorPort::Right,
                AnchorPort::BottomRight,
                AnchorPort::Bottom,
                AnchorPort::BottomLeft,
                AnchorPort::Left,
                AnchorPort::TopLeft,
            ];
            let mut best = (PointMm::new(cx, bounds.y), Vec2Mm::new(0.0, -1.0));
            let mut best_dist = f64::INFINITY;
            for candidate in candidates {
                let (pt, normal) = port_position_and_normal(bounds, candidate, peer);
                let dist = pt.distance_to(peer);
                if dist < best_dist {
                    best_dist = dist;
                    best = (pt, normal);
                }
            }
            best
        }
        AnchorPort::Top => (PointMm::new(cx, bounds.y), Vec2Mm::new(0.0, -1.0)),
        AnchorPort::TopRight => (
            PointMm::new(right, bounds.y),
            Vec2Mm::new(1.0, -1.0).normalized(),
        ),
        AnchorPort::Right => (PointMm::new(right, cy), Vec2Mm::new(1.0, 0.0)),
        AnchorPort::BottomRight => (
            PointMm::new(right, bottom),
            Vec2Mm::new(1.0, 1.0).normalized(),
        ),
        AnchorPort::Bottom => (PointMm::new(cx, bottom), Vec2Mm::new(0.0, 1.0)),
        AnchorPort::BottomLeft => (
            PointMm::new(bounds.x, bottom),
            Vec2Mm::new(-1.0, 1.0).normalized(),
        ),
        AnchorPort::Left => (PointMm::new(bounds.x, cy), Vec2Mm::new(-1.0, 0.0)),
        AnchorPort::TopLeft => (
            PointMm::new(bounds.x, bounds.y),
            Vec2Mm::new(-1.0, -1.0).normalized(),
        ),
        AnchorPort::Perimeter { t } => sample_rect_perimeter(bounds, t.rem_euclid(1.0)),
    }
}

pub fn route_connector(connector: &ConnectorNode, doc: &BiofigDocument) -> Option<RoutedConnector> {
    let source_approx = approx_endpoint_center(&connector.source, doc)?;
    let target_approx = approx_endpoint_center(&connector.target, doc)?;

    let (raw_start, start_normal) = resolve_endpoint(&connector.source, target_approx, doc)?;
    let (raw_end, end_normal) = resolve_endpoint(&connector.target, source_approx, doc)?;

    let pad = connector.style.end_padding_mm.max(0.0);
    let line_dir = Vec2Mm::new(raw_end.x - raw_start.x, raw_end.y - raw_start.y).normalized();
    let start_pad_dir = start_normal.unwrap_or(line_dir);
    let end_pad_dir = end_normal.unwrap_or_else(|| line_dir.scale(-1.0));

    let start = if matches!(connector.source, ConnectorEndpoint::Node { .. }) {
        raw_start.offset(start_pad_dir.scale(pad))
    } else {
        raw_start
    };
    let end = if matches!(connector.target, ConnectorEndpoint::Node { .. }) {
        raw_end.offset(end_pad_dir.scale(pad))
    } else {
        raw_end
    };

    match connector.routing {
        RoutingMode::Straight => {
            let dir = Vec2Mm::new(end.x - start.x, end.y - start.y).normalized();
            let midpoint = PointMm::new((start.x + end.x) * 0.5, (start.y + end.y) * 0.5);
            Some(RoutedConnector {
                start,
                end,
                start_dir: dir,
                end_dir: dir,
                midpoint,
                points: vec![start, end],
                is_cubic: false,
            })
        }
        RoutingMode::Orthogonal => {
            let horizontal_dominant = (end.x - start.x).abs() >= (end.y - start.y).abs();
            let (p1, p2) = if horizontal_dominant {
                let mid_x = (start.x + end.x) * 0.5;
                (PointMm::new(mid_x, start.y), PointMm::new(mid_x, end.y))
            } else {
                let mid_y = (start.y + end.y) * 0.5;
                (PointMm::new(start.x, mid_y), PointMm::new(end.x, mid_y))
            };
            let start_dir = Vec2Mm::new(p1.x - start.x, p1.y - start.y).normalized();
            let end_dir = Vec2Mm::new(end.x - p2.x, end.y - p2.y).normalized();
            let midpoint = PointMm::new((p1.x + p2.x) * 0.5, (p1.y + p2.y) * 0.5);
            Some(RoutedConnector {
                start,
                end,
                start_dir,
                end_dir,
                midpoint,
                points: vec![start, p1, p2, end],
                is_cubic: false,
            })
        }
        RoutingMode::CubicBezier => {
            let handle_len = (start.distance_to(end) * 0.35).clamp(4.0, 28.0);
            let c1 = start.offset(start_pad_dir.scale(handle_len));
            let c2 = end.offset(end_pad_dir.scale(handle_len));
            let midpoint = eval_cubic_midpoint(start, c1, c2, end);
            let start_dir = Vec2Mm::new(c1.x - start.x, c1.y - start.y).normalized();
            let end_dir = Vec2Mm::new(end.x - c2.x, end.y - c2.y).normalized();
            Some(RoutedConnector {
                start,
                end,
                start_dir,
                end_dir,
                midpoint,
                points: vec![start, c1, c2, end],
                is_cubic: true,
            })
        }
    }
}

fn approx_endpoint_center(endpoint: &ConnectorEndpoint, doc: &BiofigDocument) -> Option<PointMm> {
    match endpoint {
        ConnectorEndpoint::Free { point } => Some(*point),
        ConnectorEndpoint::Node { node_id, .. } => {
            doc.find_node(node_id)?.bounding_box().map(|b| b.center())
        }
    }
}

fn resolve_endpoint(
    endpoint: &ConnectorEndpoint,
    peer: PointMm,
    doc: &BiofigDocument,
) -> Option<(PointMm, Option<Vec2Mm>)> {
    match endpoint {
        ConnectorEndpoint::Free { point } => Some((*point, None)),
        ConnectorEndpoint::Node { node_id, port } => {
            let bounds = doc.find_node(node_id)?.bounding_box()?;
            let (pt, normal) = port_position_and_normal(bounds, *port, peer);
            Some((pt, Some(normal)))
        }
    }
}

fn sample_rect_perimeter(bounds: RectMm, t: f64) -> (PointMm, Vec2Mm) {
    let w = bounds.width;
    let h = bounds.height;
    let perimeter = 2.0 * (w + h);
    let dist = t * perimeter;

    if dist <= w {
        (
            PointMm::new(bounds.x + dist, bounds.y),
            Vec2Mm::new(0.0, -1.0),
        )
    } else if dist <= w + h {
        (
            PointMm::new(bounds.x + w, bounds.y + (dist - w)),
            Vec2Mm::new(1.0, 0.0),
        )
    } else if dist <= 2.0 * w + h {
        (
            PointMm::new(bounds.x + w - (dist - w - h), bounds.y + h),
            Vec2Mm::new(0.0, 1.0),
        )
    } else {
        (
            PointMm::new(bounds.x, bounds.y + h - (dist - 2.0 * w - h)),
            Vec2Mm::new(-1.0, 0.0),
        )
    }
}

fn eval_cubic_midpoint(p0: PointMm, p1: PointMm, p2: PointMm, p3: PointMm) -> PointMm {
    PointMm::new(
        0.125 * p0.x + 0.375 * p1.x + 0.375 * p2.x + 0.125 * p3.x,
        0.125 * p0.y + 0.375 * p1.y + 0.375 * p2.y + 0.125 * p3.y,
    )
}
