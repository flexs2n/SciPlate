pub mod error;
pub mod parser;
pub mod render;
pub mod structure;

pub use error::Mol3dError;
pub use parser::{
    parse_auto, parse_mmcif, parse_pdb, parse_sdf, sample_caffeine_sdf,
    sample_gpcr_helix_bundle_pdb,
};
pub use render::{Mol3dRenderConfig, MolRepresentation, render_cel_svg};
pub use structure::{
    Atom, Bond, MolecularStructure, Quat, SecondaryStructure, Vec3, covalent_radius,
    element_cpk_color, vdw_radius,
};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pdb_with_helices_and_hetatm_ligand() {
        let pdb = sample_gpcr_helix_bundle_pdb();
        let structure = parse_pdb(&pdb, "4-Helix Bundle").expect("valid pdb");
        assert_eq!(structure.chains.len(), 5);
        assert!(structure.atoms.iter().any(|a| a.is_hetatm));
        assert!(
            structure
                .atoms
                .iter()
                .any(|a| a.secondary == SecondaryStructure::Helix)
        );
    }

    #[test]
    fn parses_mmcif_atom_site_and_secondary_structure_loops() {
        let cif = "\
data_TEST
loop_
_struct_conf.conf_type_id
_struct_conf.beg_auth_asym_id
_struct_conf.beg_auth_seq_id
_struct_conf.end_auth_seq_id
HELX_P A 1 2
loop_
_struct_sheet_range.beg_auth_asym_id
_struct_sheet_range.beg_auth_seq_id
_struct_sheet_range.end_auth_seq_id
A 4 5
loop_
_atom_site.group_PDB
_atom_site.id
_atom_site.type_symbol
_atom_site.label_atom_id
_atom_site.label_comp_id
_atom_site.auth_asym_id
_atom_site.auth_seq_id
_atom_site.Cartn_x
_atom_site.Cartn_y
_atom_site.Cartn_z
ATOM 1 C CA ALA A 1 0.0 0.0 0.0
ATOM 2 C CA ALA A 2 3.8 0.5 1.2
ATOM 3 C CA GLY A 3 7.1 1.4 2.4
ATOM 4 C CA VAL A 4 10.5 2.0 3.0
ATOM 5 C CA LEU A 5 14.0 2.6 3.5
";
        let structure = parse_mmcif(cif, "mmCIF Test").expect("valid mmcif");
        assert_eq!(structure.atoms.len(), 5);
        assert_eq!(structure.chains, vec!["A"]);
        assert_eq!(structure.atoms[0].secondary, SecondaryStructure::Helix);
        assert_eq!(structure.atoms[1].secondary, SecondaryStructure::Helix);
        assert_eq!(structure.atoms[2].secondary, SecondaryStructure::Coil);
        assert_eq!(structure.atoms[3].secondary, SecondaryStructure::Sheet);
        assert_eq!(structure.atoms[4].secondary, SecondaryStructure::Sheet);
    }

    #[test]
    fn parses_v2000_sdf_molecule_with_bonds() {
        let sdf = sample_caffeine_sdf();
        let structure = parse_sdf(&sdf, "Caffeine").expect("valid sdf");
        assert_eq!(structure.atoms.len(), 9);
        assert_eq!(structure.bonds.len(), 9);
    }

    #[test]
    fn renders_cartoon_surface_and_ball_and_stick_cel_svgs() {
        let pdb = sample_gpcr_helix_bundle_pdb();
        let structure = parse_pdb(&pdb, "GPCR Bundle").unwrap();

        for rep in [
            MolRepresentation::Cartoon,
            MolRepresentation::Surface,
            MolRepresentation::BallAndStick,
        ] {
            let config = Mol3dRenderConfig {
                representation: rep,
                ..Mol3dRenderConfig::default()
            };
            let svg = render_cel_svg(&structure, &config);
            assert!(svg.starts_with("<svg "));
            assert!(svg.ends_with("</svg>"));
            assert!(svg.len() > 400);
            if rep == MolRepresentation::Surface {
                assert!(svg.contains("data-layer=\"sas_surface\""));
                assert!(svg.contains("<path d=\"M"));
            }
        }
    }

    #[test]
    fn quaternion_trackball_drag_stays_unit_length() {
        let q = Quat::IDENTITY.apply_trackball_drag(0.45, -0.32);
        let norm = (q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w).sqrt();
        assert!((norm - 1.0).abs() < 1e-6);
    }
}
