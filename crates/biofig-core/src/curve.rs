use kurbo::{CubicBez, ParamCurve, ParamCurveArclen, ParamCurveCurvature, ParamCurveDeriv, ParamCurveNearest};
use serde::{Deserialize, Serialize};

use crate::units::{PointMm, Vec2Mm};

const ARCLEN_ACCURACY: f64 = 1e-4;
const NEAREST_ACCURACY: f64 = 1e-4;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CubicSegment {
    pub p0: PointMm,
    pub p1: PointMm,
    pub p2: PointMm,
    pub p3: PointMm,
}

impl CubicSegment {
    pub const fn new(p0: PointMm, p1: PointMm, p2: PointMm, p3: PointMm) -> Self {
        Self { p0, p1, p2, p3 }
    }

    pub fn to_kurbo(self) -> CubicBez {
        CubicBez::new(
            self.p0.to_kurbo(),
            self.p1.to_kurbo(),
            self.p2.to_kurbo(),
            self.p3.to_kurbo(),
        )
    }

    pub fn from_kurbo(bez: CubicBez) -> Self {
        Self {
            p0: PointMm::from_kurbo(bez.p0),
            p1: PointMm::from_kurbo(bez.p1),
            p2: PointMm::from_kurbo(bez.p2),
            p3: PointMm::from_kurbo(bez.p3),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BezierPath {
    pub segments: Vec<CubicSegment>,
    pub closed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CurveSample {
    pub position: PointMm,
    pub tangent: Vec2Mm,
    pub normal: Vec2Mm,
    pub signed_curvature: f64,
    pub arc_length: f64,
    pub segment_index: usize,
    pub local_t: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CurveProjection {
    pub arc_length: f64,
    pub distance: f64,
    pub position: PointMm,
    pub tangent: Vec2Mm,
    pub normal: Vec2Mm,
    pub segment_index: usize,
    pub local_t: f64,
}

pub struct ArcLengthIndex {
    kurbo_segments: Vec<CubicBez>,
    cumulative_lengths: Vec<f64>,
    total_length: f64,
    closed: bool,
}

impl ArcLengthIndex {
    pub fn build(path: &BezierPath) -> Self {
        let mut kurbo_segments = Vec::with_capacity(path.segments.len());
        let mut cumulative_lengths = Vec::with_capacity(path.segments.len() + 1);
        cumulative_lengths.push(0.0);

        let mut running = 0.0;
        for segment in &path.segments {
            let bez = segment.to_kurbo();
            running += bez.arclen(ARCLEN_ACCURACY);
            kurbo_segments.push(bez);
            cumulative_lengths.push(running);
        }

        Self {
            kurbo_segments,
            cumulative_lengths,
            total_length: running,
            closed: path.closed,
        }
    }

    pub fn total_length(&self) -> f64 {
        self.total_length
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }

    pub fn sample_at(&self, raw_s: f64) -> Option<CurveSample> {
        if self.kurbo_segments.is_empty() || self.total_length <= 1e-6 {
            return None;
        }

        let s = if self.closed {
            raw_s.rem_euclid(self.total_length)
        } else {
            raw_s.clamp(0.0, self.total_length)
        };

        let seg_idx = self.segment_index_for_s(s);
        let seg_start = self.cumulative_lengths[seg_idx];
        let seg_len = self.cumulative_lengths[seg_idx + 1] - seg_start;
        let bez = self.kurbo_segments[seg_idx];
        let local_s = (s - seg_start).clamp(0.0, seg_len);
        let t = if seg_len <= 1e-9 {
            0.0
        } else {
            bez.inv_arclen(local_s, ARCLEN_ACCURACY)
        };

        let position = PointMm::from_kurbo(bez.eval(t));
        let deriv = bez.deriv().eval(t).to_vec2();
        let tangent = Vec2Mm::from_kurbo(deriv).normalized();
        let normal = tangent.perp_normal();
        let raw_curvature = bez.curvature(t);
        let signed_curvature = if raw_curvature.is_finite() {
            raw_curvature
        } else {
            0.0
        };

        Some(CurveSample {
            position,
            tangent,
            normal,
            signed_curvature,
            arc_length: s,
            segment_index: seg_idx,
            local_t: t,
        })
    }

    pub fn project(&self, point: PointMm) -> Option<CurveProjection> {
        if self.kurbo_segments.is_empty() {
            return None;
        }

        let target = point.to_kurbo();
        let mut best: Option<(usize, f64, f64)> = None;

        for (idx, bez) in self.kurbo_segments.iter().enumerate() {
            let nearest = bez.nearest(target, NEAREST_ACCURACY);
            let is_better = match best {
                Some((_, _, best_dist_sq)) => nearest.distance_sq < best_dist_sq,
                None => true,
            };
            if is_better {
                best = Some((idx, nearest.t, nearest.distance_sq));
            }
        }

        let (seg_idx, local_t, dist_sq) = best?;
        let bez = self.kurbo_segments[seg_idx];
        let prefix = self.cumulative_lengths[seg_idx];
        let partial = bez.subsegment(0.0..local_t).arclen(ARCLEN_ACCURACY);
        let arc_length = prefix + partial;

        let position = PointMm::from_kurbo(bez.eval(local_t));
        let deriv = bez.deriv().eval(local_t).to_vec2();
        let tangent = Vec2Mm::from_kurbo(deriv).normalized();
        let normal = tangent.perp_normal();

        Some(CurveProjection {
            arc_length,
            distance: dist_sq.sqrt(),
            position,
            tangent,
            normal,
            segment_index: seg_idx,
            local_t,
        })
    }

    pub fn split_at_arc_length(&self, cut_s: f64) -> Option<(BezierPath, BezierPath)> {
        if self.kurbo_segments.is_empty() || self.total_length <= 2.0 {
            return None;
        }

        let clamped_s = cut_s.clamp(1.0, self.total_length - 1.0);
        let seg_idx = self.segment_index_for_s(clamped_s);
        let seg_start = self.cumulative_lengths[seg_idx];
        let bez = self.kurbo_segments[seg_idx];
        let t = bez.inv_arclen(clamped_s - seg_start, ARCLEN_ACCURACY);

        let left_piece = CubicSegment::from_kurbo(bez.subsegment(0.0..t));
        let right_piece = CubicSegment::from_kurbo(bez.subsegment(t..1.0));

        let mut left_segments = Vec::with_capacity(seg_idx + 1);
        for seg in &self.kurbo_segments[..seg_idx] {
            left_segments.push(CubicSegment::from_kurbo(*seg));
        }
        left_segments.push(left_piece);

        let mut right_segments = Vec::with_capacity(self.kurbo_segments.len() - seg_idx);
        right_segments.push(right_piece);
        for seg in &self.kurbo_segments[(seg_idx + 1)..] {
            right_segments.push(CubicSegment::from_kurbo(*seg));
        }

        Some((
            BezierPath {
                segments: left_segments,
                closed: false,
            },
            BezierPath {
                segments: right_segments,
                closed: false,
            },
        ))
    }

    fn segment_index_for_s(&self, s: f64) -> usize {
        let upper = self.cumulative_lengths.partition_point(|&len| len <= s);
        upper.saturating_sub(1).min(self.kurbo_segments.len() - 1)
    }
}
