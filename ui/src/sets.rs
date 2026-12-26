//! Sets: a look, the look its drops switch to, their rings, and colors and reactions, under one name. A set with looks for
//! the song's other parts too is a story. Some come with WaveForm (`sets.json`), the others are saved in the Look column.
//! `Set` is also what any picture is asked for with.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
pub use waveform_engine::story::Part;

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
    /// A story: the looks of the song's other parts. `look` plays the verses and `drop` the drops.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub parts: BTreeMap<Part, String>,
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
        let pair = [Some((self.look.as_str(), self.ring.as_deref())), self.drop.as_deref().map(|d| (d, self.drop_ring.as_deref()))];
        pair.into_iter().flatten().chain(self.parts.values().map(|look| (look.as_str(), None)))
    }

    pub fn is_story(&self) -> bool {
        !self.parts.is_empty()
    }

    /// The look a part of the song is given. None: it plays with another part's.
    pub fn own_look(&self, part: Part) -> Option<&str> {
        match part {
            Part::Verse => Some(&self.look),
            Part::Drop => self.drop.as_deref(),
            _ => self.parts.get(&part).map(String::as_str),
        }
    }

    /// The look on screen in a part. A build without its own keeps what is there, which is the verses' look here.
    pub fn look_in(&self, part: Part) -> &str {
        let own = self.own_look(part).or(if part == Part::Last { self.drop.as_deref() } else { None });
        own.unwrap_or(&self.look)
    }

    /// Give a part of the song a look, or none of its own.
    pub fn cast(&mut self, part: Part, look: Option<String>) {
        match (part, look) {
            (Part::Verse, Some(look)) => self.look = look,
            (Part::Verse, None) => {}
            (Part::Drop, look) => self.drop = look,
            (part, Some(look)) => drop(self.parts.insert(part, look)),
            (part, None) => drop(self.parts.remove(&part)),
        }
    }

    /// This version has every look in it.
    pub fn is_known(&self, info: &Info) -> bool {
        self.looks().all(|(look, _)| info.visuals.iter().any(|v| v.id == look))
    }

    /// "Clouds, spikes ring, Voltage on drops", or a story's looks in the order of the song's parts.
    pub fn words(&self, info: &Info) -> String {
        if self.is_story() {
            let mut looks: Vec<String> = Part::ALL.iter().filter_map(|&part| self.own_look(part)).map(|look| info.look_title(look)).collect();
            looks.dedup();
            return looks.join(", ");
        }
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

/// What the app calls a part of the song, and when it is.
pub fn part_label(part: Part) -> (&'static str, &'static str) {
    match part {
        Part::Open => ("Opening", "From the start until the music gets going"),
        Part::Verse => ("Verse", "The body of the song, and any part without a look of its own"),
        Part::Build => ("Build", "The 8 seconds before a drop"),
        Part::Drop => ("Drop", "Every drop"),
        Part::Break => ("Break", "The quiet after a drop"),
        Part::Last => ("Last drop", "The last drop, in a song with two or more"),
        Part::End => ("Ending", "After the last drop"),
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
            assert!(!set.is_story() || set.drop.is_some(), "{}: a story without a look for its drops", set.name);
            for (look, ring) in set.looks() {
                let meta = looks.get(look).unwrap_or_else(|| panic!("{}: no look {look}", set.name));
                assert!(
                    meta["roles"].as_array().unwrap().iter().any(|r| ["main", "pick", "optin"].iter().any(|k| r == k)),
                    "{}: {look} is not shown in the app",
                    set.name
                );
                let (_, rings, _) = waveform_engine::scenes::disc_spec(root, meta).unwrap();
                assert!(ring.is_none_or(|r| rings.iter().any(|have| have == r)), "{}: {look} has no ring {ring:?}", set.name);
            }
            let kept = waveform_engine::cover::tuning(root, set.colors.as_ref()).unwrap();
            assert_eq!(kept, set.colors, "{}: the engine would keep other colors", set.name);
        }
    }

    #[test]
    fn a_story_gives_each_part_a_look() {
        let mut story = Set { drop: Some("voltage".into()), ..Set::of("ocean") };
        assert!(!story.is_story());
        story.cast(Part::Open, Some("clouds".into()));
        assert!(story.is_story());
        let on = |story: &Set| Part::ALL.map(|part| story.look_in(part).to_string());
        assert_eq!(on(&story), ["clouds", "ocean", "ocean", "voltage", "ocean", "voltage", "ocean"]);
        story.cast(Part::Last, Some("phoenix".into()));
        story.cast(Part::Verse, Some("saturn".into()));
        story.cast(Part::Verse, None); // a story always has a look for its verses
        assert_eq!(on(&story), ["clouds", "saturn", "saturn", "voltage", "saturn", "phoenix", "saturn"]);
        let kept: Set = serde_json::from_value(serde_json::to_value(&story).unwrap()).unwrap();
        assert_eq!(kept, story);
        for part in [Part::Open, Part::Last, Part::Drop] {
            story.cast(part, None);
        }
        assert_eq!(story, Set::of("saturn"));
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
