use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    pub fn plus(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }

    pub fn minus(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y, self.z - other.z)
    }

    pub fn scale(self, s: f64) -> Self {
        Self::new(self.x * s, self.y * s, self.z * s)
    }

    pub fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn cross(self, other: Self) -> Self {
        Self::new(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    pub fn length(self) -> f64 {
        self.dot(self).sqrt()
    }

    pub fn normalized(self) -> Self {
        let len = self.length();
        if len < 1e-9 {
            Self::new(0.0, 0.0, 1.0)
        } else {
            self.scale(1.0 / len)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Quat {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub w: f64,
}

impl Quat {
    pub const IDENTITY: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 0.0,
        w: 1.0,
    };

    pub fn from_array(arr: [f64; 4]) -> Self {
        Self {
            x: arr[0],
            y: arr[1],
            z: arr[2],
            w: arr[3],
        }
        .normalized()
    }

    pub fn to_array(self) -> [f64; 4] {
        [self.x, self.y, self.z, self.w]
    }

    pub fn from_axis_angle(axis: Vec3, angle_rad: f64) -> Self {
        let n = axis.normalized();
        let half = angle_rad * 0.5;
        let s = half.sin();
        Self {
            x: n.x * s,
            y: n.y * s,
            z: n.z * s,
            w: half.cos(),
        }
        .normalized()
    }

    pub fn normalized(self) -> Self {
        let len = (self.x * self.x + self.y * self.y + self.z * self.z + self.w * self.w).sqrt();
        if len < 1e-9 {
            Self::IDENTITY
        } else {
            Self {
                x: self.x / len,
                y: self.y / len,
                z: self.z / len,
                w: self.w / len,
            }
        }
    }

    pub fn compose(self, other: Self) -> Self {
        Self {
            x: self.w * other.x + self.x * other.w + self.y * other.z - self.z * other.y,
            y: self.w * other.y - self.x * other.z + self.y * other.w + self.z * other.x,
            z: self.w * other.z + self.x * other.y - self.y * other.x + self.z * other.w,
            w: self.w * other.w - self.x * other.x - self.y * other.y - self.z * other.z,
        }
        .normalized()
    }

    pub fn rotate(self, v: Vec3) -> Vec3 {
        let qv = Vec3::new(self.x, self.y, self.z);
        let t = qv.cross(v).scale(2.0);
        v.plus(t.scale(self.w)).plus(qv.cross(t))
    }

    pub fn apply_trackball_drag(self, dx_rad: f64, dy_rad: f64) -> Self {
        let qy = Self::from_axis_angle(Vec3::new(0.0, 1.0, 0.0), dx_rad);
        let qx = Self::from_axis_angle(Vec3::new(1.0, 0.0, 0.0), dy_rad);
        qx.compose(qy).compose(self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SecondaryStructure {
    Helix,
    Sheet,
    Coil,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Atom {
    pub serial: u32,
    pub name: String,
    pub residue_name: String,
    pub chain_id: String,
    pub residue_seq: i32,
    pub position: Vec3,
    pub element: String,
    pub is_hetatm: bool,
    pub secondary: SecondaryStructure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bond {
    pub a: usize,
    pub b: usize,
    pub order: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MolecularStructure {
    pub name: String,
    pub atoms: Vec<Atom>,
    pub bonds: Vec<Bond>,
    pub chains: Vec<String>,
}

impl MolecularStructure {
    pub fn from_atoms(name: impl Into<String>, atoms: Vec<Atom>, mut bonds: Vec<Bond>) -> Self {
        let chains: Vec<String> = atoms
            .iter()
            .map(|a| a.chain_id.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();

        let mut structure = Self {
            name: name.into(),
            atoms,
            bonds: Vec::new(),
            chains,
        };
        if bonds.is_empty() {
            structure.infer_covalent_bonds();
        } else {
            structure.bonds.append(&mut bonds);
        }
        structure
    }

    pub fn center_and_radius(&self) -> (Vec3, f64) {
        if self.atoms.is_empty() {
            return (Vec3::new(0.0, 0.0, 0.0), 1.0);
        }
        let mut sum = Vec3::new(0.0, 0.0, 0.0);
        for atom in &self.atoms {
            sum = sum.plus(atom.position);
        }
        let center = sum.scale(1.0 / self.atoms.len() as f64);
        let radius = self
            .atoms
            .iter()
            .map(|a| a.position.minus(center).length() + vdw_radius(&a.element))
            .fold(1.0_f64, f64::max);
        (center, radius)
    }

    pub fn infer_covalent_bonds(&mut self) {
        let count = self.atoms.len();
        if count > 4000 {
            return;
        }
        for i in 0..count {
            let ri = covalent_radius(&self.atoms[i].element);
            for j in (i + 1)..count {
                if self.atoms[i].is_hetatm != self.atoms[j].is_hetatm {
                    continue;
                }
                if !self.atoms[i].is_hetatm
                    && (self.atoms[i].chain_id != self.atoms[j].chain_id
                        || (self.atoms[i].residue_seq - self.atoms[j].residue_seq).abs() > 1)
                {
                    continue;
                }
                let max_d = ri + covalent_radius(&self.atoms[j].element) + 0.42;
                let dist = self.atoms[i].position.minus(self.atoms[j].position).length();
                if dist > 0.4 && dist <= max_d {
                    self.bonds.push(Bond { a: i, b: j, order: 1 });
                }
            }
        }
    }
}

pub fn vdw_radius(element: &str) -> f64 {
    match element.trim().to_ascii_uppercase().as_str() {
        "H" => 1.20,
        "C" => 1.70,
        "N" => 1.55,
        "O" => 1.52,
        "S" => 1.80,
        "P" => 1.80,
        "F" => 1.47,
        "CL" => 1.75,
        "MG" => 1.73,
        "ZN" => 1.39,
        "FE" => 1.56,
        _ => 1.65,
    }
}

pub fn covalent_radius(element: &str) -> f64 {
    match element.trim().to_ascii_uppercase().as_str() {
        "H" => 0.31,
        "C" => 0.76,
        "N" => 0.71,
        "O" => 0.66,
        "S" => 1.05,
        "P" => 1.07,
        "F" => 0.57,
        "CL" => 1.02,
        _ => 0.90,
    }
}

pub fn element_cpk_color(element: &str) -> &'static str {
    match element.trim().to_ascii_uppercase().as_str() {
        "C" => "#475569",
        "N" => "#2563EB",
        "O" => "#DC2626",
        "S" => "#D97706",
        "P" => "#EA580C",
        "H" => "#E2E8F0",
        "F" | "CL" => "#16A34A",
        "MG" | "ZN" | "FE" => "#7C3AED",
        _ => "#0EA5E9",
    }
}
