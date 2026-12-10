//! Per-screen `meta.yaml`: title/description/compat/params — the single source
//! of screen truth. Parsed as YAML, never executed.

use serde::Deserialize;

// The schema derives resolve `schemars::` — use rmcp's re-export so there is
// exactly one schemars version in the tree.
use rmcp::schemars;

use crate::models::param_schema::{parse_schema_from_value, ParamSchema};

/// Screen type: a single static render, an ordered deck of slides (a fixed
/// `slides:` list in meta.yaml, one `slides/{name}.svg` per slide), or a
/// **fleet** deck — a deck whose slide list is computed by the Lua script at
/// render time (one slide per online device, each showing that device's live
/// current screen). A fleet deck has a single `screen.svg` (not per-slide
/// files); the script returns the slide list in `data.devices`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScreenType {
    #[default]
    Static,
    Deck,
    Fleet,
}

#[derive(Debug, Clone)]
pub struct ScreenMeta {
    pub title: String,
    pub description: String,
    pub byonk: String,
    pub refresh: Option<u32>,
    pub params: ParamSchema,
    /// Screen type: static (default) or deck.
    pub screen_type: ScreenType,
    /// For decks: the ordered list of slide names. Each maps to
    /// `slides/{name}.svg` in the screen directory.
    pub slides: Vec<String>,
}

/// Deserialize the `type` field: "static" (default), "deck", or "fleet".
fn parse_screen_type(v: &str) -> Result<ScreenType, String> {
    match v {
        "static" | "" => Ok(ScreenType::Static),
        "deck" => Ok(ScreenType::Deck),
        "fleet" => Ok(ScreenType::Fleet),
        other => Err(format!(
            "unknown screen type '{other}' (expected 'static', 'deck', or 'fleet')"
        )),
    }
}

#[derive(Deserialize, schemars::JsonSchema)]
#[schemars(title = "meta.yaml")]
struct RawMeta {
    /// Human-readable screen title.
    title: String,
    /// One-line description of what the screen shows.
    description: String,
    /// Engine compatibility requirement: a bare `major.minor` (e.g. `"0.17"`)
    /// is read as a caret range (`^0.17`, i.e. `>=0.17.0, <0.18.0`) — not a
    /// minimum. A full semver range expression (e.g. `">=0.14, <0.17"`) is
    /// also accepted.
    byonk: String,
    /// Default refresh interval in seconds.
    #[serde(default)]
    refresh: Option<u32>,
    /// Parameter declarations, keyed by parameter name.
    #[serde(default)]
    #[schemars(with = "std::collections::HashMap<String, crate::models::param_schema::RawField>")]
    params: serde_yaml::Value,
    /// Screen type: "static" (default) or "deck".
    #[serde(default)]
    r#type: String,
    /// For decks: ordered list of slide names.
    #[serde(default)]
    slides: Vec<String>,
}

/// The JSON Schema for `meta.yaml`, generated from the very type that parses
/// it — so the contract byonk publishes to authors cannot drift away from
/// what byonk actually accepts.
pub fn meta_json_schema() -> serde_json::Value {
    serde_json::to_value(schemars::schema_for!(RawMeta)).expect("meta.yaml schema must serialize")
}

impl ScreenMeta {
    pub fn from_yaml(src: &str) -> Result<ScreenMeta, String> {
        let raw: RawMeta =
            serde_yaml::from_str(src).map_err(|e| format!("invalid meta.yaml: {e}"))?;
        let params = parse_schema_from_value(&raw.params)?;
        let screen_type = parse_screen_type(&raw.r#type)?;
        // A `deck` screen must declare its slides (they are files). A `fleet`
        // screen must NOT: its slide list is computed by the script at render
        // time, so a `slides:` key on a fleet screen is an authoring error (it
        // would be ignored and silently misleading).
        if screen_type == ScreenType::Deck && raw.slides.is_empty() {
            return Err("deck screen must define at least one slide".into());
        }
        if screen_type == ScreenType::Fleet && !raw.slides.is_empty() {
            return Err("fleet screen must not declare a slides: list (it is dynamic)".into());
        }
        Ok(ScreenMeta {
            title: raw.title,
            description: raw.description,
            byonk: raw.byonk,
            refresh: raw.refresh,
            params,
            screen_type,
            slides: raw.slides,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_full_meta() {
        let src = "title: 5-Day Forecast\ndescription: Daily conditions.\nbyonk: \"0.15\"\nrefresh: 900\nparams:\n  location:\n    type: string\n    required: true\n";
        let m = ScreenMeta::from_yaml(src).unwrap();
        assert_eq!(m.title, "5-Day Forecast");
        assert_eq!(m.description, "Daily conditions.");
        assert_eq!(m.byonk, "0.15");
        assert_eq!(m.refresh, Some(900));
        assert_eq!(m.params.fields.len(), 1);
        assert_eq!(m.screen_type, ScreenType::Static);
        assert!(m.slides.is_empty());
    }

    #[test]
    fn test_missing_title_is_error() {
        let src = "description: x\nbyonk: \"0.15\"\n";
        assert!(ScreenMeta::from_yaml(src).is_err());
    }

    #[test]
    fn test_missing_byonk_is_error() {
        let src = "title: t\ndescription: d\n";
        assert!(ScreenMeta::from_yaml(src).is_err());
    }

    #[test]
    fn test_no_params_is_empty_schema() {
        let src = "title: t\ndescription: d\nbyonk: \"0.15\"\n";
        let m = ScreenMeta::from_yaml(src).unwrap();
        assert!(m.params.fields.is_empty());
        assert_eq!(m.refresh, None);
    }

    #[test]
    fn test_deck_meta() {
        let src = "title: Q4 Board Deck\ndescription: Quarterly review.\nbyonk: \"0.20\"\ntype: deck\nslides:\n  - title\n  - revenue\n  - risks\n";
        let m = ScreenMeta::from_yaml(src).unwrap();
        assert_eq!(m.screen_type, ScreenType::Deck);
        assert_eq!(m.slides, vec!["title", "revenue", "risks"]);
    }

    #[test]
    fn test_deck_without_slides_is_error() {
        let src = "title: Bad Deck\ndescription: x\nbyonk: \"0.20\"\ntype: deck\n";
        assert!(ScreenMeta::from_yaml(src).is_err());
    }

    #[test]
    fn test_unknown_type_is_error() {
        let src = "title: x\ndescription: d\nbyonk: \"0.20\"\ntype: carousel\n";
        assert!(ScreenMeta::from_yaml(src).is_err());
    }

    #[test]
    fn test_fleet_meta() {
        let src = "title: Fleet Deck\ndescription: Live roll-call of online devices.\nbyonk: \"0.32\"\ntype: fleet\n";
        let m = ScreenMeta::from_yaml(src).unwrap();
        assert_eq!(m.screen_type, ScreenType::Fleet);
        assert!(m.slides.is_empty(), "a fleet screen has no static slides");
    }

    #[test]
    fn test_fleet_with_slides_is_error() {
        // A fleet deck's slide list is dynamic (computed by the script); a
        // `slides:` key on it is an authoring error.
        let src =
            "title: Bad Fleet\ndescription: x\nbyonk: \"0.32\"\ntype: fleet\nslides:\n  - a\n";
        assert!(ScreenMeta::from_yaml(src).is_err());
    }
}
