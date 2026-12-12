//! Machine restrictions for native Nix resources. Read on each dispatch, including
//! resource subprocesses of a service running across a system activation.
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::Value;

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct Policy {
    deployment: Deployment,
    source: Option<String>,
    strict: bool,
}

#[derive(Default, Deserialize, PartialEq)]
#[serde(rename_all = "kebab-case")]
enum Deployment {
    #[default]
    Auto,
    ProfileOnly,
}

impl Policy {
    pub fn read() -> Result<Self> {
        let raw = crate::policy::read()?.unwrap_or_default().nix;
        raw.map(Self::parse)
            .transpose()
            .map(Option::unwrap_or_default)
    }

    fn parse(raw: Value) -> Result<Self> {
        let policy: Self = serde_json::from_value(raw).context("invalid nix machine policy")?;
        ensure!(
            !policy.strict || policy.source.is_some(),
            "strict Nix policy requires a pinned source"
        );
        if let Some(source) = &policy.source {
            // Deliberately narrow grammar. No fragments, extra query parameters,
            // credentials, local working trees, branches or indirect registry IDs.
            let pinned = regex::Regex::new(concat!(
                r"\A(?:github:[A-Za-z0-9_-]+/[A-Za-z0-9_.-]+/[0-9a-f]{40}",
                r"|git\+https://[A-Za-z0-9.-]+(?::[0-9]+)?/[A-Za-z0-9_./-]+\?rev=[0-9a-f]{40}",
                r"|path:/nix/store/[0-9abcdfghijklmnpqrsvwxyz]{32}-[A-Za-z0-9._+-]+)\z"
            ))?;
            ensure!(
                pinned.is_match(source),
                "expected a pinned Nix source (full Git revision or immutable store path)"
            );
        }
        Ok(policy)
    }

    pub fn profile_only(&self) -> bool {
        self.deployment == Deployment::ProfileOnly
    }

    pub fn allow_declaration(&self) -> Result<()> {
        ensure!(
            !self.profile_only(),
            "profile-only Nix policy forbids configuration changes; ask your administrator to manage existing declarations"
        );
        Ok(())
    }

    pub fn source(&self, props: &Value) -> Result<Option<&str>> {
        if props.get("flake").is_some() {
            ensure!(
                !self.strict,
                "strict Nix policy forbids collection-local flakes"
            );
            return Ok(None);
        }
        if let Some(explicit) = props.get("nixpkgs") {
            let same = explicit
                .as_str()
                .is_some_and(|s| Some(s) == self.source.as_deref());
            ensure!(
                !self.strict || same,
                "Nix source is not approved by machine policy"
            );
            if !same {
                return Ok(None);
            }
        }
        Ok(self.source.as_deref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_exact_pins_override_the_registry() {
        let rev = "a".repeat(40);
        for source in [
            format!("github:NixOS/nixpkgs/{rev}"),
            format!("git+https://mirror.example/org/packages?rev={rev}"),
            format!("path:/nix/store/{}-source", "0".repeat(32)),
        ] {
            let p =
                Policy::parse(json!({"source":source,"strict":true,"deployment":"profile-only"}))
                    .unwrap();
            assert!(p.allow_declaration().is_err());
            for props in [
                json!({}),
                json!({"nixpkgs":source}),
                json!({"targetVersion":"1.0"}),
            ] {
                assert_eq!(p.source(&props).unwrap(), Some(source.as_str()));
            }
            for props in [
                json!({"nixpkgs":"nixpkgs"}),
                json!({"flake":"files/app"}),
                json!({"nixpkgs":null}),
            ] {
                assert!(p.source(&props).is_err());
            }
        }
        for source in [
            "nixpkgs",
            "github:NixOS/nixpkgs/main",
            "path:/tmp/flake",
            "git+https://mirror/pkg?rev=abcd",
        ] {
            assert!(Policy::parse(json!({"source":source})).is_err());
        }
        assert!(Policy::parse(json!({"strict":true})).is_err());
        assert!(Policy::default().allow_declaration().is_ok());
    }
}
