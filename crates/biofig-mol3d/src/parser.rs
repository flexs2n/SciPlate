use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;

use crate::error::Mol3dError;
use crate::structure::{Atom, Bond, MolecularStructure, SecondaryStructure, Vec3};

pub fn parse_auto(
    input: &str,
    format_hint: Option<&str>,
    name: impl Into<String>,
) -> Result<MolecularStructure, Mol3dError> {
    let title = name.into();
    if let Some(hint) = format_hint {
        match hint.trim().to_ascii_lowercase().as_str() {
            "cif" | "mmcif" => return parse_mmcif(input, title),
            "sdf" | "mol" => return parse_sdf(input, title),
            "pdb" => return parse_pdb(input, title),
            _ => {}
        }
    }
    if input.contains("_atom_site.") {
        parse_mmcif(input, title)
    } else if input.contains("V2000") {
        parse_sdf(input, title)
    } else {
        parse_pdb(input, title)
    }
}

pub fn parse_pdb(input: &str, name: impl Into<String>) -> Result<MolecularStructure, Mol3dError> {
    let mut helix_ranges: Vec<(String, i32, i32)> = Vec::new();
    let mut sheet_ranges: Vec<(String, i32, i32)> = Vec::new();
    let mut atoms = Vec::new();
    let mut serial_to_index: HashMap<u32, usize> = HashMap::new();
    let mut raw_conect: Vec<(u32, u32)> = Vec::new();

    for line in input.lines() {
        if line.starts_with("HELIX ") && line.len() >= 37 {
            let chain = slice_trim(line, 19, 20).to_string();
            let start = slice_trim(line, 21, 25).parse::<i32>().unwrap_or(0);
            let end = slice_trim(line, 33, 37).parse::<i32>().unwrap_or(0);
            helix_ranges.push((chain, start, end));
        } else if line.starts_with("SHEET ") && line.len() >= 37 {
            let chain = slice_trim(line, 21, 22).to_string();
            let start = slice_trim(line, 22, 26).parse::<i32>().unwrap_or(0);
            let end = slice_trim(line, 33, 37).parse::<i32>().unwrap_or(0);
            sheet_ranges.push((chain, start, end));
        } else if (line.starts_with("ATOM  ") || line.starts_with("HETATM")) && line.len() >= 54 {
            let is_hetatm = line.starts_with("HETATM");
            let serial = slice_trim(line, 6, 11).parse::<u32>().unwrap_or(atoms.len() as u32 + 1);
            let atom_name = slice_trim(line, 12, 16).to_string();
            let residue_name = slice_trim(line, 17, 20).to_string();
            let chain_raw = slice_trim(line, 21, 22);
            let chain_id = if chain_raw.is_empty() {
                "A".to_string()
            } else {
                chain_raw.to_string()
            };
            let residue_seq = slice_trim(line, 22, 26).parse::<i32>().unwrap_or(1);
            let x = slice_trim(line, 30, 38)
                .parse::<f64>()
                .map_err(|e| Mol3dError::ParseError(e.to_string()))?;
            let y = slice_trim(line, 38, 46)
                .parse::<f64>()
                .map_err(|e| Mol3dError::ParseError(e.to_string()))?;
            let z = slice_trim(line, 46, 54)
                .parse::<f64>()
                .map_err(|e| Mol3dError::ParseError(e.to_string()))?;

            let element_raw = if line.len() >= 78 {
                slice_trim(line, 76, 78)
            } else {
                ""
            };
            let element = if element_raw.is_empty() {
                infer_element_from_name(&atom_name)
            } else {
                element_raw.to_ascii_uppercase()
            };

            let secondary = classify_secondary(&chain_id, residue_seq, &helix_ranges, &sheet_ranges);
            let idx = atoms.len();
            serial_to_index.insert(serial, idx);
            atoms.push(Atom {
                serial,
                name: atom_name,
                residue_name,
                chain_id,
                residue_seq,
                position: Vec3::new(x, y, z),
                element,
                is_hetatm,
                secondary,
            });
        } else if let Some(rest) = line.strip_prefix("CONECT") {
            let nums: Vec<u32> = rest
                .split_whitespace()
                .filter_map(|t| t.parse::<u32>().ok())
                .collect();
            if nums.len() >= 2 {
                let origin = nums[0];
                for &target in &nums[1..] {
                    if origin < target {
                        raw_conect.push((origin, target));
                    }
                }
            }
        }
    }

    if atoms.is_empty() {
        return Err(Mol3dError::EmptyStructure);
    }

    let bonds: Vec<Bond> = raw_conect
        .into_iter()
        .filter_map(|(a, b)| {
            let ia = *serial_to_index.get(&a)?;
            let ib = *serial_to_index.get(&b)?;
            Some(Bond {
                a: ia,
                b: ib,
                order: 1,
            })
        })
        .collect();

    Ok(MolecularStructure::from_atoms(name, atoms, bonds))
}

pub fn parse_mmcif(input: &str, name: impl Into<String>) -> Result<MolecularStructure, Mol3dError> {
    let lines: Vec<&str> = input.lines().collect();
    let mut i = 0;
    let mut atoms = Vec::new();
    let mut helix_ranges: Vec<(String, i32, i32)> = Vec::new();
    let mut sheet_ranges: Vec<(String, i32, i32)> = Vec::new();

    while i < lines.len() {
        if lines[i].trim() == "loop_" {
            let mut columns = Vec::new();
            i += 1;
            while i < lines.len() && lines[i].trim().starts_with('_') {
                columns.push(lines[i].trim().to_string());
                i += 1;
            }
            let col_idx: BTreeMap<&str, usize> = columns
                .iter()
                .enumerate()
                .map(|(idx, col)| (col.as_str(), idx))
                .collect();

            let is_atom_site = columns.iter().any(|c| c.starts_with("_atom_site."));
            let is_struct_conf = columns.iter().any(|c| c.starts_with("_struct_conf."));
            let is_sheet_range = columns.iter().any(|c| c.starts_with("_struct_sheet_range."));

            if is_atom_site || is_struct_conf || is_sheet_range {
                while i < lines.len() {
                    let trimmed = lines[i].trim();
                    if trimmed.is_empty()
                        || trimmed.starts_with('#')
                        || trimmed.starts_with("loop_")
                        || trimmed.starts_with('_')
                    {
                        break;
                    }
                    let tokens = split_cif_row(trimmed);
                    if tokens.len() >= columns.len() {
                        if is_atom_site
                            && let Some(atom) =
                                build_cif_atom(&tokens, &col_idx, atoms.len() as u32 + 1)
                        {
                            atoms.push(atom);
                        } else if is_struct_conf {
                            collect_cif_helix_range(&tokens, &col_idx, &mut helix_ranges);
                        } else if is_sheet_range {
                            collect_cif_sheet_range(&tokens, &col_idx, &mut sheet_ranges);
                        }
                    }
                    i += 1;
                }
                continue;
            }
        }
        i += 1;
    }

    if atoms.is_empty() {
        return Err(Mol3dError::EmptyStructure);
    }

    for atom in &mut atoms {
        if !atom.is_hetatm {
            atom.secondary = classify_secondary(
                &atom.chain_id,
                atom.residue_seq,
                &helix_ranges,
                &sheet_ranges,
            );
        }
    }

    Ok(MolecularStructure::from_atoms(name, atoms, Vec::new()))
}

pub fn parse_sdf(input: &str, name: impl Into<String>) -> Result<MolecularStructure, Mol3dError> {
    let lines: Vec<&str> = input.lines().collect();
    if lines.len() < 5 {
        return Err(Mol3dError::ParseError("SDF file too short".to_string()));
    }
    let counts_line = lines[3];
    let counts: Vec<&str> = counts_line.split_whitespace().collect();
    let atom_count: usize = counts
        .first()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| Mol3dError::ParseError("missing SDF atom count".to_string()))?;
    let bond_count: usize = counts
        .get(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);

    let mut atoms = Vec::with_capacity(atom_count);
    for idx in 0..atom_count {
        let Some(line) = lines.get(4 + idx) else {
            break;
        };
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 4 {
            continue;
        }
        let x = parts[0]
            .parse::<f64>()
            .map_err(|e| Mol3dError::ParseError(e.to_string()))?;
        let y = parts[1]
            .parse::<f64>()
            .map_err(|e| Mol3dError::ParseError(e.to_string()))?;
        let z = parts[2]
            .parse::<f64>()
            .map_err(|e| Mol3dError::ParseError(e.to_string()))?;
        let element = parts[3].to_ascii_uppercase();
        atoms.push(Atom {
            serial: (idx + 1) as u32,
            name: format!("{}{}", element, idx + 1),
            residue_name: "LIG".to_string(),
            chain_id: "L".to_string(),
            residue_seq: 1,
            position: Vec3::new(x, y, z),
            element,
            is_hetatm: true,
            secondary: SecondaryStructure::Coil,
        });
    }

    let mut bonds = Vec::with_capacity(bond_count);
    for idx in 0..bond_count {
        let Some(line) = lines.get(4 + atom_count + idx) else {
            break;
        };
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 3
            && let (Ok(a), Ok(b), Ok(order)) = (
                parts[0].parse::<usize>(),
                parts[1].parse::<usize>(),
                parts[2].parse::<u8>(),
            )
            && a >= 1
            && b >= 1
            && a <= atoms.len()
            && b <= atoms.len()
        {
            bonds.push(Bond {
                a: a - 1,
                b: b - 1,
                order,
            });
        }
    }

    if atoms.is_empty() {
        return Err(Mol3dError::EmptyStructure);
    }
    Ok(MolecularStructure::from_atoms(name, atoms, bonds))
}

pub fn sample_gpcr_helix_bundle_pdb() -> String {
    let mut pdb = String::new();
    let _ = writeln!(pdb, "HEADER    SYNTHETIC 4-HELIX TRANSMEMBRANE BUNDLE");
    let _ = writeln!(pdb, "HELIX    1   1 ALA A    1  ALA A   16  1");
    let _ = writeln!(pdb, "HELIX    2   2 ALA B    1  ALA B   16  1");
    let _ = writeln!(pdb, "HELIX    3   3 ALA C    1  ALA C   16  1");
    let _ = writeln!(pdb, "HELIX    4   4 ALA D    1  ALA D   16  1");

    let chains = [
        ("A", -5.2, -4.5, 1.0),
        ("B", 5.2, -4.5, -1.0),
        ("C", 5.2, 4.5, 1.0),
        ("D", -5.2, 4.5, -1.0),
    ];

    let mut serial = 1;
    for (chain, ox, oy, dir) in chains {
        for res in 1..=16 {
            let theta = res as f64 * 1.7453;
            let x = ox + 2.3 * theta.cos();
            let y = oy + 2.3 * theta.sin();
            let z = (res as f64 - 8.5) * 1.5 * dir;
            let _ = writeln!(
                pdb,
                "ATOM  {:5}  CA  ALA {}{:4}    {:8.3}{:8.3}{:8.3}  1.00 20.00           C",
                serial, chain, res, x, y, z
            );
            serial += 1;
        }
    }

    let ligand = [
        ("C", 0.0, 0.0, 0.0),
        ("C", 1.4, 0.2, 0.3),
        ("N", 2.2, 1.3, 0.1),
        ("C", 1.5, 2.5, -0.2),
        ("O", 2.1, 3.6, -0.4),
        ("C", 0.1, 2.3, -0.3),
        ("C", -0.6, 1.1, -0.2),
    ];
    for (idx, (elem, x, y, z)) in ligand.iter().enumerate() {
        let _ = writeln!(
            pdb,
            "HETATM{:5}  {:<3} LIG L 201    {:8.3}{:8.3}{:8.3}  1.00 10.00          {:>2}",
            serial + idx,
            format!("{}{}", elem, idx + 1),
            x,
            y,
            z,
            elem
        );
    }
    pdb.push_str("END\n");
    pdb
}

pub fn sample_caffeine_sdf() -> String {
    let mut sdf = String::new();
    sdf.push_str("Caffeine\n  SciPlate  3D\n\n");
    sdf.push_str("  9  9  0  0  0  0  0  0  0  0999 V2000\n");
    sdf.push_str("    0.0000    0.0000    0.0000 N   0  0  0  0  0  0\n");
    sdf.push_str("    1.3400    0.2200    0.0500 C   0  0  0  0  0  0\n");
    sdf.push_str("    2.0200    1.4100   -0.0200 N   0  0  0  0  0  0\n");
    sdf.push_str("    1.2800    2.5800   -0.0800 C   0  0  0  0  0  0\n");
    sdf.push_str("   -0.1100    2.4500   -0.0500 C   0  0  0  0  0  0\n");
    sdf.push_str("   -0.7200    1.1800    0.0100 C   0  0  0  0  0  0\n");
    sdf.push_str("   -1.0800    3.4400   -0.0900 N   0  0  0  0  0  0\n");
    sdf.push_str("   -2.2500    2.7800   -0.0400 C   0  0  0  0  0  0\n");
    sdf.push_str("   -2.0500    1.4400    0.0200 N   0  0  0  0  0  0\n");
    sdf.push_str("  1  2  1  0\n");
    sdf.push_str("  2  3  1  0\n");
    sdf.push_str("  3  4  1  0\n");
    sdf.push_str("  4  5  1  0\n");
    sdf.push_str("  5  6  2  0\n");
    sdf.push_str("  6  1  1  0\n");
    sdf.push_str("  5  7  1  0\n");
    sdf.push_str("  7  8  1  0\n");
    sdf.push_str("  8  9  2  0\n");
    sdf.push_str("M  END\n$$$$\n");
    sdf
}

fn build_cif_atom(
    tokens: &[String],
    col_idx: &BTreeMap<&str, usize>,
    fallback_serial: u32,
) -> Option<Atom> {
    let get = |key: &str| col_idx.get(key).and_then(|&idx| tokens.get(idx)).map(String::as_str);
    let x = get("_atom_site.Cartn_x")?.parse::<f64>().ok()?;
    let y = get("_atom_site.Cartn_y")?.parse::<f64>().ok()?;
    let z = get("_atom_site.Cartn_z")?.parse::<f64>().ok()?;
    let group = get("_atom_site.group_PDB").unwrap_or("ATOM");
    let serial = get("_atom_site.id")
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(fallback_serial);
    let atom_name = get("_atom_site.label_atom_id")
        .or_else(|| get("_atom_site.auth_atom_id"))
        .unwrap_or("CA")
        .to_string();
    let residue_name = get("_atom_site.label_comp_id")
        .or_else(|| get("_atom_site.auth_comp_id"))
        .unwrap_or("ALA")
        .to_string();
    let chain_id = get("_atom_site.auth_asym_id")
        .or_else(|| get("_atom_site.label_asym_id"))
        .unwrap_or("A")
        .to_string();
    let residue_seq = get("_atom_site.auth_seq_id")
        .or_else(|| get("_atom_site.label_seq_id"))
        .and_then(|s| s.parse::<i32>().ok())
        .unwrap_or(1);
    let element = get("_atom_site.type_symbol")
        .map(|s| s.to_ascii_uppercase())
        .unwrap_or_else(|| infer_element_from_name(&atom_name));

    Some(Atom {
        serial,
        name: atom_name,
        residue_name,
        chain_id,
        residue_seq,
        position: Vec3::new(x, y, z),
        element,
        is_hetatm: group.eq_ignore_ascii_case("HETATM"),
        secondary: SecondaryStructure::Coil,
    })
}

fn collect_cif_helix_range(
    tokens: &[String],
    col_idx: &BTreeMap<&str, usize>,
    out: &mut Vec<(String, i32, i32)>,
) {
    let get = |key: &str| col_idx.get(key).and_then(|&idx| tokens.get(idx)).map(String::as_str);
    let conf_type = get("_struct_conf.conf_type_id").unwrap_or("HELX_P");
    if !conf_type.to_ascii_uppercase().starts_with("HELX") {
        return;
    }
    let chain = get("_struct_conf.beg_auth_asym_id")
        .or_else(|| get("_struct_conf.beg_label_asym_id"))
        .unwrap_or("A");
    let Some(start) = get("_struct_conf.beg_auth_seq_id")
        .or_else(|| get("_struct_conf.beg_label_seq_id"))
        .and_then(|s| s.parse::<i32>().ok())
    else {
        return;
    };
    let Some(end) = get("_struct_conf.end_auth_seq_id")
        .or_else(|| get("_struct_conf.end_label_seq_id"))
        .and_then(|s| s.parse::<i32>().ok())
    else {
        return;
    };
    out.push((chain.to_string(), start.min(end), start.max(end)));
}

fn collect_cif_sheet_range(
    tokens: &[String],
    col_idx: &BTreeMap<&str, usize>,
    out: &mut Vec<(String, i32, i32)>,
) {
    let get = |key: &str| col_idx.get(key).and_then(|&idx| tokens.get(idx)).map(String::as_str);
    let chain = get("_struct_sheet_range.beg_auth_asym_id")
        .or_else(|| get("_struct_sheet_range.beg_label_asym_id"))
        .unwrap_or("A");
    let Some(start) = get("_struct_sheet_range.beg_auth_seq_id")
        .or_else(|| get("_struct_sheet_range.beg_label_seq_id"))
        .and_then(|s| s.parse::<i32>().ok())
    else {
        return;
    };
    let Some(end) = get("_struct_sheet_range.end_auth_seq_id")
        .or_else(|| get("_struct_sheet_range.end_label_seq_id"))
        .and_then(|s| s.parse::<i32>().ok())
    else {
        return;
    };
    out.push((chain.to_string(), start.min(end), start.max(end)));
}

fn split_cif_row(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;

    for ch in line.chars() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            } else {
                current.push(ch);
            }
        } else if ch == '\'' || ch == '"' {
            quote = Some(ch);
        } else if ch.is_whitespace() {
            if !current.is_empty() {
                out.push(std::mem::take(&mut current));
            }
        } else {
            current.push(ch);
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

fn slice_trim(line: &str, start: usize, end: usize) -> &str {
    let safe_start = start.min(line.len());
    let safe_end = end.min(line.len());
    line[safe_start..safe_end].trim()
}

fn classify_secondary(
    chain: &str,
    seq: i32,
    helices: &[(String, i32, i32)],
    sheets: &[(String, i32, i32)],
) -> SecondaryStructure {
    if helices
        .iter()
        .any(|(c, start, end)| c == chain && seq >= *start && seq <= *end)
    {
        return SecondaryStructure::Helix;
    }
    if sheets
        .iter()
        .any(|(c, start, end)| c == chain && seq >= *start && seq <= *end)
    {
        return SecondaryStructure::Sheet;
    }
    SecondaryStructure::Coil
}

fn infer_element_from_name(atom_name: &str) -> String {
    let trimmed = atom_name.trim();
    if trimmed == "CA" || trimmed == "CB" || trimmed == "CG" || trimmed == "CD" {
        return "C".to_string();
    }
    trimmed
        .chars()
        .find(|c| c.is_ascii_alphabetic())
        .map(|c| c.to_ascii_uppercase().to_string())
        .unwrap_or_else(|| "C".to_string())
}
