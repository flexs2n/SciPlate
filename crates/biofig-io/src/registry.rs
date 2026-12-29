use std::fs;
use std::path::Path;

use biofig_core::{LicensePolicy, derive_icon_aliases, expand_search_terms};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::IoError;

fn default_quality_score() -> f32 {
    50.0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IconRecord {
    pub id: String,
    pub name: String,
    pub category: String,
    pub author: String,
    pub source: String,
    pub spdx: String,
    pub url: Option<String>,
    pub sha256: String,
    pub svg_inline: String,
    #[serde(default)]
    pub aliases: String,
    #[serde(default = "default_quality_score")]
    pub quality_score: f32,
}

#[derive(Debug, Deserialize)]
struct FixtureManifestEntry {
    id: String,
    name: String,
    file: String,
    source: String,
    author: String,
    spdx: String,
    url: Option<String>,
}

pub struct IconRegistry {
    conn: Connection,
}

impl IconRegistry {
    pub fn open_file(path: &Path) -> Result<Self, IoError> {
        let conn = Connection::open(path)?;
        let registry = Self { conn };
        registry.init_schema()?;
        Ok(registry)
    }

    pub fn open_in_memory() -> Result<Self, IoError> {
        let conn = Connection::open_in_memory()?;
        let registry = Self { conn };
        registry.init_schema()?;
        Ok(registry)
    }

    fn init_schema(&self) -> Result<(), IoError> {
        self.conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS icons (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                category TEXT NOT NULL,
                author TEXT NOT NULL,
                source TEXT NOT NULL,
                spdx TEXT NOT NULL,
                url TEXT,
                sha256 TEXT NOT NULL,
                svg_inline TEXT NOT NULL,
                aliases TEXT NOT NULL DEFAULT '',
                quality_score REAL NOT NULL DEFAULT 50.0
            );",
        )?;

        let has_aliases = self.table_has_column("icons", "aliases")?;
        if !has_aliases {
            self.conn
                .execute("ALTER TABLE icons ADD COLUMN aliases TEXT NOT NULL DEFAULT ''", [])?;
        }
        let has_quality = self.table_has_column("icons", "quality_score")?;
        if !has_quality {
            self.conn.execute(
                "ALTER TABLE icons ADD COLUMN quality_score REAL NOT NULL DEFAULT 50.0",
                [],
            )?;
        }

        let fts_has_aliases = self.table_has_column("icons_fts", "aliases")?;
        if !fts_has_aliases {
            self.conn.execute_batch(
                "DROP TABLE IF EXISTS icons_fts;
                CREATE VIRTUAL TABLE icons_fts USING fts5(
                    id UNINDEXED,
                    name,
                    category,
                    aliases,
                    author,
                    source,
                    spdx
                );",
            )?;
            self.rebuild_fts_from_icons()?;
        }
        Ok(())
    }

    fn table_has_column(&self, table: &str, col_name: &str) -> Result<bool, IoError> {
        let sql = format!("PRAGMA table_info({})", table);
        let mut stmt = self.conn.prepare(&sql)?;
        let names = stmt
            .query_map([], |row| row.get::<_, String>(1))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(names.iter().any(|n| n.eq_ignore_ascii_case(col_name)))
    }

    fn rebuild_fts_from_icons(&self) -> Result<(), IoError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, category, aliases, author, source, spdx FROM icons",
        )?;
        let rows = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut update_aliases = self
            .conn
            .prepare("UPDATE icons SET aliases = ?1 WHERE id = ?2")?;
        let mut insert_fts = self.conn.prepare(
            "INSERT INTO icons_fts (id, name, category, aliases, author, source, spdx)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )?;
        for (id, name, category, aliases, author, source, spdx) in rows {
            let resolved_aliases = if aliases.trim().is_empty() {
                let derived = derive_icon_aliases(&name, &category, &source);
                if !derived.is_empty() {
                    update_aliases.execute(params![derived, id])?;
                }
                derived
            } else {
                aliases
            };
            insert_fts.execute(params![
                id,
                name,
                category,
                resolved_aliases,
                author,
                source,
                spdx
            ])?;
        }
        Ok(())
    }

    pub fn upsert_icon(&self, icon: &IconRecord) -> Result<(), IoError> {
        let aliases = if icon.aliases.trim().is_empty() {
            derive_icon_aliases(&icon.name, &icon.category, &icon.source)
        } else {
            icon.aliases.clone()
        };
        let quality = if icon.quality_score <= 0.0 {
            50.0
        } else {
            icon.quality_score
        };

        self.conn.execute(
            "INSERT OR REPLACE INTO icons (id, name, category, author, source, spdx, url, sha256, svg_inline, aliases, quality_score)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                icon.id,
                icon.name,
                icon.category,
                icon.author,
                icon.source,
                icon.spdx,
                icon.url,
                icon.sha256,
                icon.svg_inline,
                aliases,
                quality,
            ],
        )?;
        self.conn
            .execute("DELETE FROM icons_fts WHERE id = ?1", params![icon.id])?;
        self.conn.execute(
            "INSERT INTO icons_fts (id, name, category, aliases, author, source, spdx)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                icon.id,
                icon.name,
                icon.category,
                aliases,
                icon.author,
                icon.source,
                icon.spdx,
            ],
        )?;
        Ok(())
    }

    pub fn upsert_batch(&mut self, icons: &[IconRecord]) -> Result<usize, IoError> {
        let tx = self.conn.transaction()?;
        {
            let mut insert_icon = tx.prepare(
                "INSERT OR REPLACE INTO icons (id, name, category, author, source, spdx, url, sha256, svg_inline, aliases, quality_score)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            )?;
            let mut delete_fts = tx.prepare("DELETE FROM icons_fts WHERE id = ?1")?;
            let mut insert_fts = tx.prepare(
                "INSERT INTO icons_fts (id, name, category, aliases, author, source, spdx)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?;

            for icon in icons {
                let aliases = if icon.aliases.trim().is_empty() {
                    derive_icon_aliases(&icon.name, &icon.category, &icon.source)
                } else {
                    icon.aliases.clone()
                };
                let quality = if icon.quality_score <= 0.0 {
                    50.0
                } else {
                    icon.quality_score
                };

                insert_icon.execute(params![
                    icon.id,
                    icon.name,
                    icon.category,
                    icon.author,
                    icon.source,
                    icon.spdx,
                    icon.url,
                    icon.sha256,
                    icon.svg_inline,
                    aliases,
                    quality,
                ])?;
                delete_fts.execute(params![icon.id])?;
                insert_fts.execute(params![
                    icon.id,
                    icon.name,
                    icon.category,
                    aliases,
                    icon.author,
                    icon.source,
                    icon.spdx,
                ])?;
            }
        }
        tx.commit()?;
        Ok(icons.len())
    }

    pub fn import_manifest_dir(&self, fixtures_dir: &Path) -> Result<usize, IoError> {
        let manifest_path = fixtures_dir.join("manifest.json");
        let manifest_raw = fs::read_to_string(&manifest_path)?;
        let entries: Vec<FixtureManifestEntry> = serde_json::from_str(&manifest_raw)?;

        let mut imported = 0;
        for entry in entries {
            let svg_path = fixtures_dir.join(&entry.file);
            let svg_inline = fs::read_to_string(&svg_path)?;
            let sha256 = compute_sha256(svg_inline.as_bytes());
            let category = extract_category(&entry.source);
            let aliases = derive_icon_aliases(&entry.name, &category, &entry.source);
            self.upsert_icon(&IconRecord {
                id: entry.id,
                name: entry.name,
                category,
                author: entry.author,
                source: entry.source,
                spdx: entry.spdx,
                url: entry.url,
                sha256,
                svg_inline,
                aliases,
                quality_score: 75.0,
            })?;
            imported += 1;
        }
        Ok(imported)
    }

    pub fn count(&self) -> Result<usize, IoError> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM icons", [], |row| row.get(0))?;
        Ok(count as usize)
    }

    pub fn get_by_id(&self, id: &str) -> Result<Option<IconRecord>, IoError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, category, author, source, spdx, url, sha256, svg_inline, aliases, quality_score
             FROM icons WHERE id = ?1",
        )?;
        let mut rows = stmt.query(params![id])?;
        if let Some(row) = rows.next()? {
            Ok(Some(row_to_icon(row)?))
        } else {
            Ok(None)
        }
    }

    pub fn search(
        &self,
        query: &str,
        policy: LicensePolicy,
        limit: usize,
    ) -> Result<Vec<IconRecord>, IoError> {
        let trimmed = query.trim();
        let records = if trimmed.is_empty() {
            let mut stmt = self.conn.prepare(
                "SELECT id, name, category, author, source, spdx, url, sha256, svg_inline, aliases, quality_score
                 FROM icons ORDER BY quality_score DESC, name ASC LIMIT ?1",
            )?;
            let rows = stmt.query_map(params![limit as i64 * 2], row_to_icon)?;
            rows.collect::<Result<Vec<_>, _>>()?
        } else {
            let fts_query = build_fts_query(trimmed);
            if fts_query.is_empty() {
                Vec::new()
            } else {
                let mut stmt = self.conn.prepare(
                    "SELECT i.id, i.name, i.category, i.author, i.source, i.spdx, i.url, i.sha256, i.svg_inline, i.aliases, i.quality_score
                     FROM icons i
                     INNER JOIN icons_fts f ON f.id = i.id
                     WHERE icons_fts MATCH ?1
                     ORDER BY (bm25(icons_fts, 0.0, 6.0, 2.5, 3.0, 1.0, 1.0, 0.5) - (i.quality_score * 0.03))
                     LIMIT ?2",
                )?;
                let rows = stmt.query_map(params![fts_query, limit as i64 * 3], row_to_icon)?;
                rows.collect::<Result<Vec<_>, _>>()?
            }
        };

        Ok(records
            .into_iter()
            .filter(|rec| is_allowed_by_policy(&rec.spdx, policy))
            .take(limit)
            .collect())
    }
}

pub fn compute_sha256(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

fn row_to_icon(row: &rusqlite::Row<'_>) -> rusqlite::Result<IconRecord> {
    Ok(IconRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        category: row.get(2)?,
        author: row.get(3)?,
        source: row.get(4)?,
        spdx: row.get(5)?,
        url: row.get(6)?,
        sha256: row.get(7)?,
        svg_inline: row.get(8)?,
        aliases: row.get(9)?,
        quality_score: row.get::<_, f64>(10)? as f32,
    })
}

fn sanitize_fts_token(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_' || *c == ' ')
        .collect::<String>()
        .trim()
        .to_string()
}

fn build_fts_query(raw: &str) -> String {
    let expanded = expand_search_terms(raw);
    if expanded.is_empty() {
        return raw
            .split_whitespace()
            .map(sanitize_fts_token)
            .filter(|t| !t.is_empty())
            .map(|t| format!("\"{}\"*", t))
            .collect::<Vec<_>>()
            .join(" ");
    }

    expanded
        .into_iter()
        .filter_map(|group| {
            let clauses: Vec<String> = group
                .into_iter()
                .map(|term| sanitize_fts_token(&term))
                .filter(|t| !t.is_empty())
                .map(|t| {
                    if t.contains(' ') {
                        format!("\"{}\"", t)
                    } else {
                        format!("\"{}\"*", t)
                    }
                })
                .collect();
            if clauses.is_empty() {
                None
            } else if clauses.len() == 1 {
                Some(clauses[0].clone())
            } else {
                Some(format!("({})", clauses.join(" OR ")))
            }
        })
        .collect::<Vec<_>>()
        .join(" AND ")
}

fn is_allowed_by_policy(spdx: &str, policy: LicensePolicy) -> bool {
    let upper = spdx.trim().to_ascii_uppercase();
    match policy {
        LicensePolicy::Unrestricted => true,
        LicensePolicy::Cc0Only => upper == "CC0-1.0" || upper == "UNLICENSE",
        LicensePolicy::CcBySafe => {
            !upper.contains("-SA")
                && !upper.contains("-NC")
                && matches!(
                    upper.as_str(),
                    "CC0-1.0" | "UNLICENSE" | "CC-BY-3.0" | "CC-BY-4.0" | "MIT" | "APACHE-2.0"
                )
        }
    }
}

fn extract_category(source: &str) -> String {
    if let Some(start) = source.find('(')
        && let Some(end) = source.rfind(')')
        && end > start + 1
    {
        return source[start + 1..end].replace('_', " ");
    }
    source.to_string()
}
