use std::collections::BTreeSet;

use crate::templates::{TemplateInfo, list_pathway_templates};

const CONCEPT_GROUPS: &[&[&str]] = &[
    &["cd279", "pd-1", "pd1", "pdcd1", "checkpoint", "exhausted", "t cell", "t-cell"],
    &["cd274", "pd-l1", "pdl1", "b7-h1", "checkpoint", "tumor", "ligand"],
    &["cd152", "ctla-4", "ctla4", "checkpoint", "t cell", "t-cell"],
    &["cd8", "ctl", "cytotoxic", "t cell", "t-cell", "t lymphocyte", "lymphocyte", "immune"],
    &["cd4", "helper", "th1", "th2", "th17", "treg", "t cell", "t-cell", "lymphocyte"],
    &["cd19", "cd20", "b cell", "b-cell", "plasma cell", "lymphocyte", "antibody"],
    &["car-t", "cart", "chimeric antigen receptor", "immunological synapse", "perforin", "granzyme", "t cell"],
    &["igg", "antibody", "immunoglobulin", "fab", "fc", "mab", "monoclonal", "antigen"],
    &["mhc", "hla", "tcr", "antigen presentation", "apc", "dendritic", "costimulation", "cd28"],
    &["macrophage", "monocyte", "microglia", "phagocyte", "myeloid", "innate"],
    &["nk cell", "natural killer", "cytotoxic", "perforin", "granzyme"],
    &["cytokine", "interleukin", "il-2", "il-6", "tnf", "interferon", "ifn", "chemokine"],
    &["complement", "c1q", "c3", "c5b", "mac", "opsonization", "lysis"],
    &["gpcr", "7-tm", "7tm", "heptahelical", "transmembrane", "receptor", "g-protein", "signaling"],
    &["rtk", "egfr", "her2", "vegfr", "tyrosine kinase", "receptor", "dimer"],
    &["ion channel", "channel", "cav", "nav", "kv", "ampa", "nmda", "gaba", "calcium", "ca2+"],
    &["kinase", "mapk", "erk", "raf", "mek", "ras", "akt", "mtor", "jak", "stat", "phosphorylation"],
    &["dna", "dsdna", "double helix", "helix", "chromatin", "chromosome", "genome", "gene", "nucleic"],
    &["plasmid", "vector", "cloning", "gibson", "cassette", "promoter", "backbone", "dna"],
    &["rna", "mrna", "sgrna", "sirna", "mirna", "transcript", "ribosome", "translation", "nucleic"],
    &["crispr", "cas9", "cas12", "rnp", "ribonucleoprotein", "gene editing", "nhej", "hdr", "sgrna"],
    &["protein", "polypeptide", "peptide", "enzyme", "pdb", "alphafold", "alpha helix", "beta sheet"],
    &["protac", "ubiquitin", "proteasome", "e3 ligase", "degradation", "degrader"],
    &["lnp", "lipid nanoparticle", "nanoparticle", "liposome", "exosome", "vesicle", "endosome", "endocytosis"],
    &["mitochondrion", "mitochondria", "mito", "atp", "oxphos", "cristae", "metabolism"],
    &["nucleus", "nuclear", "nucleolus", "nuclear envelope", "transcription"],
    &["endoplasmic reticulum", "golgi", "lysosome", "autophagy", "secretory"],
    &["membrane", "phospholipid", "bilayer", "lipid", "plasma membrane", "leaflet"],
    &["neuron", "synapse", "axon", "dendrite", "neurotransmitter", "epsp", "vesicle", "presynaptic", "postsynaptic"],
    &["bbb", "blood brain barrier", "blood-brain barrier", "astrocyte", "pericyte", "tight junction", "endothelium"],
    &["blood vessel", "vessel", "capillary", "endothelium", "angiogenesis", "erythrocyte", "rbc", "vascular"],
    &["tumor", "cancer", "oncology", "tme", "microenvironment", "metastasis", "caf", "stroma"],
    &["elisa", "microplate", "96-well", "plate", "hrp", "assay", "immunoassay", "absorbance"],
    &["western blot", "sds-page", "immunoblot", "gel", "blot", "kda", "ladder", "electrophoresis"],
    &["flow cytometry", "facs", "gating", "fsc", "ssc", "fluorophore", "cytometry", "cytoflex"],
    &["pcr", "qpcr", "rt-pcr", "thermocycler", "amplification", "primer", "dna"],
    &["scrna-seq", "rna-seq", "rnaseq", "single cell", "spatial", "sequencing", "illumina", "transcriptomics", "heatmap"],
    &["microscope", "microscopy", "confocal", "fluorescence", "micrograph", "scale bar"],
    &["pipette", "centrifuge", "beaker", "flask", "petri", "tube", "eppendorf", "thermometer", "labware"],
    &["mouse", "murine", "rat", "rodent", "zebrafish", "in vivo", "cohort", "dosing", "xenograft"],
    &["ipsc", "ipscs", "stem cell", "organoid", "pluripotent", "differentiation", "embryo"],
    &["virus", "viral", "aav", "lentivirus", "capsid", "spike", "bacteriophage", "pathogen"],
    &["bacteria", "bacterial", "microbe", "prokaryote", "e. coli", "colony", "culture"],
];

fn normalize_text(raw: &str) -> String {
    raw.to_ascii_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '+' {
                c
            } else {
                ' '
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn contains_term(haystack: &str, term: &str) -> bool {
    if haystack == term {
        return true;
    }
    let padded_hay = format!(" {} ", haystack);
    let padded_term = format!(" {} ", term);
    if padded_hay.contains(&padded_term) {
        return true;
    }
    if term.len() >= 5 && haystack.contains(term) {
        return true;
    }
    false
}

pub fn derive_icon_aliases(name: &str, category: &str, source: &str) -> String {
    let combined = normalize_text(&format!("{} {} {}", name, category, source));
    let mut aliases = BTreeSet::new();

    for group in CONCEPT_GROUPS {
        let matched = group.iter().any(|term| contains_term(&combined, term));
        if matched {
            for &term in *group {
                if !contains_term(&combined, term) {
                    aliases.insert(term.to_string());
                }
            }
        }
    }

    aliases.into_iter().collect::<Vec<_>>().join(" ")
}

pub fn expand_search_terms(query: &str) -> Vec<Vec<String>> {
    let normalized = normalize_text(query);
    if normalized.is_empty() {
        return Vec::new();
    }

    let mut phrase_hits = Vec::new();
    for group in CONCEPT_GROUPS {
        for &term in *group {
            if term.contains(' ') && contains_term(&normalized, term) {
                let mut set = BTreeSet::new();
                set.insert(term.to_string());
                for &syn in *group {
                    set.insert(syn.to_string());
                }
                phrase_hits.push(set.into_iter().collect());
                break;
            }
        }
    }
    if !phrase_hits.is_empty() {
        return phrase_hits;
    }

    let mut groups_out = Vec::new();
    for token in normalized.split_whitespace() {
        let mut expanded = BTreeSet::new();
        expanded.insert(token.to_string());
        for group in CONCEPT_GROUPS {
            let token_matches = group.iter().any(|&term| {
                term == token
                    || (token.len() >= 3 && term.starts_with(token))
                    || (term.len() >= 4 && token.starts_with(term))
            });
            if token_matches {
                for &syn in *group {
                    expanded.insert(syn.to_string());
                }
            }
        }
        groups_out.push(expanded.into_iter().collect());
    }
    groups_out
}

pub fn suggest_matching_templates(query: &str, limit: usize) -> Vec<TemplateInfo> {
    if limit == 0 {
        return Vec::new();
    }
    let term_groups = expand_search_terms(query);
    if term_groups.is_empty() {
        return Vec::new();
    }

    let raw_norm = normalize_text(query);
    let mut scored: Vec<(usize, TemplateInfo)> = list_pathway_templates()
        .into_iter()
        .filter_map(|tpl| {
            let haystack = normalize_text(&format!(
                "{} {} {} {}",
                tpl.id.replace('_', " "),
                tpl.name,
                tpl.category,
                tpl.description
            ));
            let mut score = 0usize;
            if haystack.contains(&raw_norm) {
                score += 10;
            }
            let mut matched_groups = 0usize;
            for group in &term_groups {
                let mut group_hits = 0usize;
                for term in group {
                    if contains_term(&haystack, term) {
                        group_hits += if term == &raw_norm { 8 } else { 3 };
                    }
                }
                if group_hits > 0 {
                    matched_groups += 1;
                    score += group_hits;
                }
            }
            if matched_groups == term_groups.len() && score > 0 {
                Some((score, tpl))
            } else {
                None
            }
        })
        .collect();

    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
    scored.into_iter().take(limit).map(|(_, tpl)| tpl).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_cd_markers_and_biomedical_synonyms() {
        let expanded = expand_search_terms("CD279");
        assert_eq!(expanded.len(), 1);
        assert!(expanded[0].iter().any(|t| t == "pd-1"));
        assert!(expanded[0].iter().any(|t| t == "checkpoint"));

        let aliases = derive_icon_aliases("Mitochondrion", "Intracellular components", "SciPlate");
        assert!(aliases.contains("oxphos"));
        assert!(aliases.contains("atp"));
    }

    #[test]
    fn suggests_paired_templates_via_ontology_synonyms() {
        let checkpoint_tpls = suggest_matching_templates("CD279", 3);
        assert!(
            checkpoint_tpls
                .iter()
                .any(|t| t.id == "tumor_microenvironment")
        );

        let rnp_tpls = suggest_matching_templates("RNP", 3);
        assert!(rnp_tpls.iter().any(|t| t.id == "crispr_cas9"));

        let facs_tpls = suggest_matching_templates("FACS", 3);
        assert!(facs_tpls.iter().any(|t| t.id == "flow_cytometry_gating"));
    }
}
