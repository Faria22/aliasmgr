//! Serializable catalog specification.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Result, anyhow};
use serde::{Deserialize, Serialize};

use super::types::{Alias, AliasCatalog};

fn enabled_by_default() -> bool {
    true
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AliasSpec {
    pub command: String,

    #[serde(default = "enabled_by_default")]
    pub enabled: bool,

    #[serde(default)]
    pub global: bool,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,

    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub tags: BTreeSet<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
pub enum AliasSpecTypes {
    Simple(String),
    // Decode after matching so the untagged enum cannot hide field errors.
    Detailed(toml::Table),
}

#[derive(Serialize, Deserialize)]
pub struct AliasCatalogSpec {
    #[serde(flatten)]
    pub aliases: BTreeMap<String, AliasSpecTypes>,
}

pub fn convert_spec_to_catalog(spec: AliasCatalogSpec) -> Result<AliasCatalog> {
    let aliases = spec
        .aliases
        .into_iter()
        .map(|(name, spec)| {
            let alias = match spec {
                AliasSpecTypes::Simple(command) => Alias::new(command, true, false),
                AliasSpecTypes::Detailed(table) => {
                    let spec: AliasSpec = table
                        .try_into()
                        .map_err(|error| anyhow!("invalid alias '{name}': {error}"))?;
                    Alias {
                        command: spec.command,
                        enabled: spec.enabled,
                        global: spec.global,
                        description: spec.description,
                        tags: spec.tags,
                        detailed: true,
                    }
                }
            };
            Ok((name, alias))
        })
        .collect::<Result<_>>()?;
    Ok(AliasCatalog { aliases })
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn converts_mixed_simple_and_detailed_aliases() {
        let spec: AliasCatalogSpec = toml::from_str(
            r#"
            ll = "ls -la"
            test = { command = "cargo test", description = "Run tests", tags = ["dev", "rust"] }
            "#,
        )
        .unwrap();
        let catalog = convert_spec_to_catalog(spec).unwrap();

        assert!(!catalog.aliases["ll"].detailed);
        assert_eq!(
            catalog.aliases["test"].description.as_deref(),
            Some("Run tests")
        );
        assert_eq!(
            catalog.aliases["test"]
                .tags
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            ["dev", "rust"]
        );
    }
}
