//! Sets: a look, the look its drops switch to, their rings, and colors and reactions, under one name. Some come with
//! WaveForm (`sets.json`), the others are saved in the Look column. `Set` is also what any picture is asked for with.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::colors::Own;
use crate::model::Info;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Set {
    pub name: String,
    pub look: String,
    /// The look every drop switches to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drop: Option<String>,
    /// The rings of the two looks ("spikes", "none"), in place of the ones Settings keep for them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ring: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drop_ring: Option<String>,
    /// Colors, framing and reactions (`colors::Own`), over each song's own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colors: Option<Value>,
    /// What it is like, in a few words.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
}

impl Set {
    /// One look on its own, as Settings have it.
    pub fn of(look: &str) -> Set {
        Set { look: look.to_string(), ..Set::default() }
    }

    /// Its looks, each with the ring it is given.
    pub fn looks(&self) -> impl Iterator<Item = (&str, Option<&str>)> {
        [Some((self.look.as_str(), self.ring.as_deref())), self.drop.as_deref().map(|d| (d, self.drop_ring.as_deref()))].into_iter().flatten()
    }

    /// This version has every look in it.
    pub fn is_known(&self, info: &Info) -> bool {
        self.looks().all(|(look, _)| info.visuals.iter().any(|v| v.id == look))
    }

    /// "Clouds, spikes ring, Voltage on drops".
    pub fn words(&self, info: &Info) -> String {
        let ring = self.ring.as_ref().filter(|r| *r != "none").map_or(String::new(), |r| format!(", {r} ring"));
        let drop = self.drop.as_ref().map_or(String::new(), |d| format!(", {} on drops", info.look_title(d)));
        format!("{}{ring}{drop}", info.look_title(&self.look))
    }

    /// The colors a song is made with in this set: the set's over the song's own.
    pub fn colors_over(&self, song: Option<&Value>) -> Option<Value> {
        match &self.colors {
            Some(set) => Own::from_value(Some(set)).over(&Own::from_value(song)).to_value(),
            None => song.cloned(),
        }
    }
}

/// The sets WaveForm comes with.
pub fn ready_made() -> &'static [Set] {
    static SETS: std::sync::OnceLock<Vec<Set>> = std::sync::OnceLock::new();
    SETS.get_or_init(|| serde_json::from_str(include_str!("sets.json")).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Every ready-made set can be made by this version: its looks are in shaders/scenes and shown in the app, its rings
    /// are ones those looks have, and its colors are what the engine takes.
    #[test]
    fn every_ready_made_set_can_be_made() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let looks = waveform_engine::scenes::manifest(root);
        let sets: Vec<Set> = serde_json::from_str(include_str!("sets.json")).expect("sets.json");
        assert!(sets.len() >= 8);
        for (i, set) in sets.iter().enumerate() {
            assert!(!set.name.is_empty() && !set.note.is_empty() && sets[..i].iter().all(|s| s.name != set.name), "{set:?}");
            assert!(set.drop.as_ref() != Some(&set.look), "{}: the same look twice", set.name);
            for (look, ring) in set.looks() {
                let meta = looks.get(look).unwrap_or_else(|| panic!("{}: no look {look}", set.name));
                assert!(meta["roles"].as_array().unwrap().iter().any(|r| ["main", "pick", "optin"].iter().any(|k| r == k)), "{}: {look} is not shown in the app", set.name);
                let (_, rings, _) = waveform_engine::scenes::disc_spec(root, meta).unwrap();
                assert!(ring.is_none_or(|r| rings.iter().any(|have| have == r)), "{}: {look} has no ring {ring:?}", set.name);
            }
            let kept = waveform_engine::cover::tuning(root, set.colors.as_ref()).unwrap();
            assert_eq!(kept, set.colors, "{}: the engine would keep other colors", set.name);
        }
    }

    #[test]
    fn a_set_goes_over_the_songs_own_colors() {
        let set = Set { colors: Some(json!({"from": "ember", "react": {"flash": 0.5}})), ..Set::of("ocean") };
        let song = json!({"hue": 40.0, "vivid": 1.5, "react": {"flash": 1.5, "camera": 0.2}, "fit": 0.5, "badge": "cover"});
        assert_eq!(set.colors_over(Some(&song)), Some(json!({"from": "ember", "react": {"flash": 0.5, "camera": 0.2}, "fit": 0.5, "badge": "cover"})));
        assert_eq!(set.colors_over(None), set.colors);
        assert_eq!(Set::of("ocean").colors_over(Some(&song)), Some(song));
    }
}
