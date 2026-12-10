//! The chicken sings: a melody's syllables (the same [`SungNote`]s the human voice sings, from any
//! language front end) turned into a score of call keys for the [`chicken`](super::chicken).
//!
//! The words are shaped by the chicken's mouth and tongue (see `chicken.rs`: a talking bird's way),
//! while the syrinx, the air sacs and the delivery below keep it a chicken:
//!
//! - **vowels** place the tongue and set the beak gape: "ee" the tongue high under the palate,
//!   "ah" pulled back into the throat with the beak wide, "oo" bunched at the back with the beak
//!   nearly closed. A diphthong moves to its second vowel late in the note.
//! - **consonants**: lip sounds (b, p, m, f, v, w) close the beak; t, d, n, l, s seal or narrow
//!   the tongue at the front of the mouth, sh, ch, y further back, k, g, ng at the back; h and the
//!   glottal stop narrow or close the larynx. Stops seal (air-sac pressure builds and bursts out
//!   on release: the "b" of "buk", the "k" of "kaak"); fricatives leave a slit that hisses;
//!   voiceless sounds stop the syrinx; nasals hum behind the closed mouth (there is no nose to
//!   let them out).
//! - each note starts with a pressure accent that decays: the chicken's swell ("bu-KAAAK"); its
//!   pitch scoops up into the note, since pitch rides on the breath.
//! - words are cut apart (the gate dips) the way a chicken's calls are; phrases breathe.
//! - by default it **cackles** rather than sings (`cackle`): each syllable is a cluck that starts
//!   above its note and falls, a held vowel is broken into "a-a-a" clucks by the larynx (five to
//!   eight a second, as a hen's cackle), every syllable is cut from the next, and a phrase's last
//!   long note is a short "KAAAK" that swells above the note, then silence.
//!
//! Onset consonants land before the beat, as the human singer's do.

use super::types::{CallKey, Curve};
use crate::math::{js_max, js_min, midi_to_hz};
use crate::phonetics::sing::SungNote;
use crate::phonetics::{Segment, Syllable};
use serde::{Deserialize, Serialize};

/// How the chicken sings (all but `bpm` default when left out of JSON).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChickenSingOptions {
    pub bpm: f64,
    /// semitones added to every note
    pub shift: f64,
    /// chick 0 ↔ hen 0.6 ↔ rooster 1
    pub size: f64,
    /// air-sac pressure between accents (kPa)
    pub pressure: f64,
    /// 0..1, the syrinx's rasp
    pub harsh: f64,
    /// 0..1, jitter and detune
    pub rough: f64,
    /// 0..1: how far apart words are cut (0 legato, 1 clucky staccato)
    pub staccato: f64,
    /// plan time of the first note's beat (its onset consonants come before)
    pub t0: f64,
    /// 0..1: how much it cackles instead of singing. At 1 every syllable is a cluck that starts
    /// high and falls, a held vowel is broken into "a-a-a" clucks by the larynx, every syllable
    /// is cut from the next, the voice rasps on each accent, and a phrase's long last note swells
    /// into a "KAAAK"; at 0 it holds its notes like a singer
    pub cackle: f64,
}

impl Default for ChickenSingOptions {
    fn default() -> Self {
        ChickenSingOptions { bpm: 100.0, shift: 0.0, size: 0.6, pressure: 1.8, harsh: 0.5, rough: 0.3, staccato: 0.6, t0: 0.3, cackle: 1.0 }
    }
}

/// The articulation the chicken holds for a sound.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shape {
    gape: f64,
    throat: f64,
    /// where the tongue rises (0 back in the throat … 1 just behind the beak), and how far
    /// (0 flat … 1 sealing the mouth)
    tongue: f64,
    height: f64,
    larynx: f64,
    voice: f64,
    breath: f64,
}

impl Shape {
    const fn vowel(tongue: f64, height: f64, gape: f64, throat: f64) -> Shape {
        Shape { gape, throat, tongue, height, larynx: 1.0, voice: 1.0, breath: 0.0 }
    }
    fn keys(&self) -> [(&'static str, f64); 7] {
        [("gape", self.gape), ("throat", self.throat), ("tongue", self.tongue), ("height", self.height), ("larynx", self.larynx), ("voice", self.voice), ("breath", self.breath)]
    }
}

/// a neutral, half-open "uh"
const SCHWA: Shape = Shape::vowel(0.5, 0.0, 0.55, 1.5);

/// The tongue, beak and throat for one vowel symbol (the first vowel letter of an IPA string).
fn vowel_char(c: char) -> Option<Shape> {
    Some(match c {
        'i' | 'y' | 'ɨ' | 'ʉ' => Shape::vowel(0.88, 0.85, 0.75, 3.0),
        'ɪ' | 'ʏ' => Shape::vowel(0.8, 0.7, 0.7, 2.2),
        'e' | 'ø' => Shape::vowel(0.78, 0.65, 0.75, 2.0),
        'ɛ' | 'œ' => Shape::vowel(0.7, 0.45, 0.85, 1.6),
        'æ' | 'a' | 'ɐ' | 'ɶ' => Shape::vowel(0.2, 0.6, 1.0, 0.7),
        'ɑ' | 'ɒ' => Shape::vowel(0.0, 0.8, 1.0, 0.5),
        'ʌ' => Shape::vowel(0.2, 0.5, 0.85, 1.0),
        'ɔ' | 'ɤ' => Shape::vowel(0.15, 0.7, 0.45, 1.0),
        'o' => Shape::vowel(0.35, 0.7, 0.3, 1.5),
        'u' | 'ɯ' => Shape::vowel(0.5, 0.82, 0.15, 2.5),
        'ʊ' => Shape::vowel(0.45, 0.6, 0.3, 2.0),
        'ə' | 'ɜ' | 'ɝ' | 'ɚ' | 'ɘ' | 'ɵ' => SCHWA,
        _ => return None,
    })
}

/// A vowel's main shape and, for a diphthong ("aɪ", "oʊ"), the shape it glides to.
fn vowel(seg: &Segment) -> (Shape, Option<Shape>) {
    let shapes: Vec<Shape> = seg.ipa.chars().filter_map(vowel_char).collect();
    match shapes.as_slice() {
        [] => (SCHWA, None),
        [v] => (*v, None),
        [v, .., w] => (*v, if w != v { Some(*w) } else { None }),
    }
}

/// The params a vowel holds (IPA), for analysis (`examples/chicken_formants.rs`).
pub fn vowel_params(ipa: &str) -> Vec<(&'static str, f64)> {
    vowel(&Segment { ipa: ipa.into(), ..Default::default() }).0.keys().to_vec()
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Manner {
    Stop,
    Fricative,
    Nasal,
    Approximant,
}

/// A consonant: what the chicken closes, and for how long (s).
fn consonant(seg: &Segment) -> (Shape, Manner, f64) {
    let ipa = seg.ipa.as_str();
    let c = ipa.chars().next().unwrap_or('ə');
    let voiceless = matches!(c, 'p' | 't' | 'k' | 'c' | 'q' | 'ʔ' | 'f' | 's' | 'ʃ' | 'θ' | 'x' | 'h' | 'χ' | 'ç' | 'ɸ' | 'ʍ' | 'ɕ' | 'ʂ');
    let manner = match c {
        'p' | 'b' | 't' | 'd' | 'k' | 'g' | 'ɡ' | 'c' | 'ɟ' | 'q' | 'ɢ' | 'ʔ' | 'ʈ' | 'ɖ' => Manner::Stop,
        'm' | 'n' | 'ŋ' | 'ɲ' | 'ɳ' | 'ɴ' => Manner::Nasal,
        'f' | 'v' | 's' | 'z' | 'ʃ' | 'ʒ' | 'θ' | 'ð' | 'x' | 'ɣ' | 'h' | 'ɦ' | 'χ' | 'ʁ' | 'ç' | 'ɸ' | 'β' | 'ɕ' | 'ʑ' | 'ʂ' | 'ʐ' => Manner::Fricative,
        _ => Manner::Approximant,
    };
    let labial = matches!(c, 'p' | 'b' | 'm' | 'f' | 'v' | 'w' | 'ɸ' | 'β' | 'ʍ' | 'ʋ');
    // the glottal sounds close the larynx, as the chicken cuts its calls
    let glottal = matches!(c, 'h' | 'ɦ' | 'ʔ');
    // where the tongue closes: the front of the mouth (t, s, n, l), the palate (sh, ch, y) or the
    // back (k, g, ng)
    let place = match c {
        'k' | 'g' | 'ɡ' | 'ŋ' | 'x' | 'ɣ' | 'q' | 'ɢ' | 'χ' | 'ʁ' | 'ɴ' | 'w' | 'ʍ' => 0.55,
        'ʃ' | 'ʒ' | 'ç' | 'ʝ' | 'c' | 'ɟ' | 'ɲ' | 'j' | 'ɕ' | 'ʑ' | 'ʎ' => 0.85,
        'ɹ' | 'r' | 'ɾ' | 'ɻ' | 'ʂ' | 'ʐ' | 'ɖ' | 'ʈ' | 'ɳ' => 0.88,
        _ => 1.0,
    };
    // how far the tongue (or the beak) closes: a stop seals, a fricative leaves a hissing slit
    let close = match manner {
        Manner::Stop | Manner::Nasal => 1.0,
        Manner::Fricative => 0.95,
        Manner::Approximant => 0.7,
    };
    let mut s = Shape { gape: 0.45, throat: 1.5, tongue: place, height: close, larynx: 1.0, voice: if voiceless { 0.0 } else { 1.0 }, breath: 0.0 };
    if labial {
        // the beak closes (f, v: nearly); the tongue rests
        s.gape = (1.0 - close) * 0.3;
        s.height = 0.2;
        s.tongue = 0.5;
    } else if glottal {
        s.larynx = if c == 'ʔ' { 0.0 } else { 0.25 };
        s.height = 0.0;
        s.tongue = 0.5;
    }
    match manner {
        Manner::Stop => {
            // a voiced stop keeps a little voicing (the pressure behind the closure still rises)
            if !voiceless {
                s.voice = 0.35;
            }
        }
        Manner::Fricative => {
            // the valves open for the airflow a hiss needs
            s.breath = if glottal { 0.45 } else { 0.7 };
            if !voiceless {
                s.voice = 0.5;
            }
        }
        // a chicken has no nose to let a nasal out: a hum behind the closed mouth (nearly closed
        // would hiss)
        Manner::Nasal => s.voice = 0.8,
        Manner::Approximant => match c {
            'w' | 'ʍ' => s = Shape { gape: 0.12, throat: 2.5, tongue: 0.55, height: 0.85, larynx: 1.0, voice: 1.0, breath: 0.0 },
            'j' => s = Shape { gape: 0.6, throat: 2.5, tongue: 0.8, height: 0.88, larynx: 1.0, voice: 1.0, breath: 0.0 },
            // l: the tip touches, but the air flows round it
            'l' | 'ɫ' | 'ʎ' => s.height = 0.8,
            // r: bunched, the beak a little rounded
            'ɹ' | 'r' | 'ɾ' | 'ɻ' => {
                s.height = 0.7;
                s.tongue = 0.75;
                s.gape = 0.35;
                s.throat = 1.0;
            }
            _ => {}
        },
    }
    let len = match manner {
        Manner::Stop => 0.055,
        Manner::Fricative => 0.11,
        Manner::Nasal => 0.065,
        Manner::Approximant => 0.05,
    };
    (s, manner, len)
}

/// Total length of a consonant cluster (s), squeezed to fit `room`.
fn cluster(segs: &[Segment], room: f64) -> (Vec<(Shape, Manner, f64)>, f64) {
    let mut c: Vec<_> = segs.iter().map(consonant).collect();
    let total: f64 = c.iter().map(|x| x.2).sum();
    let k = if total > room && total > 0.0 { room / total } else { 1.0 };
    for x in &mut c {
        x.2 *= k;
    }
    (c, total * k)
}

fn push(keys: &mut Vec<CallKey>, t: f64, shape: &Shape, extra: &[(&'static str, f64)], curve: Option<Curve>) {
    let mut v: Vec<(&'static str, f64)> = shape.keys().to_vec();
    v.extend_from_slice(extra);
    let mut k = CallKey::new(t, &v);
    if let Some(c) = curve {
        k = k.curve(c);
    }
    keys.push(k);
}

/// Consonants from `a`, each held then released toward `then` (written by the next key).
fn consonants(keys: &mut Vec<CallKey>, mut t: f64, c: &[(Shape, Manner, f64)]) {
    for (s, manner, len) in c {
        // close quickly, hold, and leave the last moment for the release
        let hold = if *manner == Manner::Stop { 0.8 } else { 0.7 };
        push(keys, t + js_min(0.012, len * 0.25), s, &[], None);
        push(keys, t + len * hold, s, &[], None);
        t += len;
    }
}

/// A held vowel from `from` to `to` broken into clucks `period` apart: before each, the larynx
/// snaps shut for a moment (a glottal "k"), then the cluck starts high, with a pressure kick, and
/// falls. The pitch falls through each cluck from `hz · (1 + 0.08c)` to `hz · (1 − 0.06c)`.
fn clucks(keys: &mut Vec<CallKey>, from: f64, to: f64, period: f64, hz: f64, p: f64, harsh: f64, c: f64) {
    let n = ((to - from) / period - 0.6).floor();
    if n < 1.0 || c <= 0.0 {
        return;
    }
    let period = (to - from) / (n + 0.6);
    for k in 1..=(n as usize) {
        let tp = from + k as f64 * period;
        keys.push(CallKey::new(tp - 0.04, &[("larynx", 1.0), ("gate", 1.0), ("pitch", hz * (1.0 - 0.06 * c))]).curve(Curve::Exp));
        keys.push(CallKey::new(tp - 0.024, &[("larynx", 1.0 - c), ("gate", 1.0 - 0.85 * c)]));
        keys.push(CallKey::new(tp - 0.006, &[("larynx", 1.0 - c), ("gate", 1.0 - 0.85 * c)]));
        keys.push(CallKey::new(tp, &[("larynx", 1.0), ("gate", 1.0), ("pitch", hz * (1.0 + 0.08 * c)), ("pressure", p * (1.0 + 0.45 * c)), ("harsh", harsh)]).curve(Curve::Step));
        keys.push(CallKey::new(tp + js_min(0.08, period * 0.5), &[("pressure", p)]));
    }
    keys.push(CallKey::new(to, &[("pitch", hz * (1.0 - 0.06 * c))]).curve(Curve::Exp));
}

/// The score for a melody: keys for the chicken's params and its gate, from `t = 0`.
pub fn sing_keys(notes: &[SungNote], o: &ChickenSingOptions) -> Vec<CallKey> {
    let beat = 60.0 / js_max(20.0, o.bpm);
    let p = o.pressure;
    let mut keys = vec![CallKey::new(
        0.0,
        &[("gate", 0.0), ("size", o.size), ("harsh", o.harsh), ("rough", o.rough), ("tension", 0.45), ("pressure", p), ("larynx", 1.0), ("voice", 1.0), ("breath", 0.0)],
    )];
    let melisma = |s: &Syllable| s.melisma == Some(true);
    let c = js_max(0.0, js_min(1.0, o.cackle));
    // the rasp on each accent, and between them
    let harsh_hi = js_min(1.0, o.harsh + 0.4 * c);
    let harsh_lo = js_min(1.0, o.harsh + 0.15 * c);
    // a hen's cackle clucks five to eight times a second
    let period = js_max(0.12, js_min(0.2, beat / 3.0));
    let mut t = o.t0;
    // the gate is open (breath flowing) from the previous note
    let mut flowing = false;
    // the syllable whose vowel is being held through melisma notes, and its shapes
    let mut held: Option<(&Syllable, Shape, Option<Shape>)> = None;
    // where the previous note's keys end (onsets must not reach back past it), and its pitch
    let mut free = 0.0;
    let mut prev_hz = 0.0;
    for (i, n) in notes.iter().enumerate() {
        let dur = n.beats * beat;
        let (ts, te) = (t, t + dur);
        t = te;
        if n.midi <= 0.0 {
            // a rest (midi <= 0, as in `render notes`): the note before it ended its phrase
            continue;
        }
        let hz = midi_to_hz(n.midi + o.shift);
        let s = &n.syl;
        let next_melisma = notes.get(i + 1).is_some_and(|m| m.midi > 0.0 && melisma(&m.syl));
        // a breath follows: the phrase ends, a rest comes, or the song does
        let breath = s.phrase_end || notes.get(i + 1).is_none_or(|m| m.midi <= 0.0);
        let (mut main, mut glide) = if melisma(s) {
            match held {
                Some((_, m, g)) => (g.unwrap_or(m), None),
                None => vowel(&s.nucleus),
            }
        } else {
            vowel(&s.nucleus)
        };
        // a cackling vowel is a little breathy (air rushing past the syrinx)
        main.breath = js_max(main.breath, 0.03 * c);
        if let Some(g) = glide.as_mut() {
            g.breath = js_max(g.breath, 0.03 * c);
        }
        // the syllable that owns this note's coda and word/phrase end: the first note of a melisma
        let owner = if melisma(s) { held.map(|h| h.0).unwrap_or(s) } else { s };
        if !melisma(s) {
            held = Some((s, main, glide));
            // onset consonants, before the beat, in the time the note before left them (see `next_on`)
            let (cons, len) = cluster(&s.onset, js_max(0.0, js_min(0.2, ts - free)));
            let a = ts - len;
            if !flowing {
                // breathe in, then open the air sacs at the first closure: pressure builds behind it
                keys.push(CallKey::new(a - 0.03, &[("gate", 0.0)]));
                keys.push(CallKey::new(a, &[("gate", 1.0)]));
            } else {
                keys.push(CallKey::new(a, &[("gate", 1.0)]));
            }
            consonants(&mut keys, a, &cons);
            // the vowel: a singer's pitch scoops up into the note, a cackle's starts above it and
            // falls; the pressure accent (stronger when cackling) decays
            let scoop = if cons.is_empty() && !flowing { 0.88 } else { 0.93 };
            let from = hz * (scoop + (1.1 - scoop) * c);
            push(&mut keys, ts, &main, &[("gate", 1.0), ("pitch", from), ("pressure", p * (1.45 + 0.5 * c)), ("harsh", harsh_hi)], Some(Curve::Step));
            keys.push(CallKey::new(ts + js_min(0.06, dur * 0.3), &[("pitch", hz * (1.0 + 0.02 * c))]).curve(Curve::Exp));
            keys.push(CallKey::new(ts + js_min(0.18, dur * 0.6), &[("pressure", p), ("harsh", harsh_lo)]));
        } else {
            // a held vowel moves to the new pitch (a slur)
            keys.push(CallKey::new(ts, &[("pitch", prev_hz)]));
            keys.push(CallKey::new(ts + js_min(0.05, dur * 0.3), &[("pitch", hz)]).curve(Curve::Exp));
            keys.push(CallKey::new(ts, &[("pressure", p * 1.15)]));
            keys.push(CallKey::new(ts + js_min(0.15, dur * 0.5), &[("pressure", p)]));
        }
        if next_melisma {
            // a melisma's notes cluck through to the next one
            clucks(&mut keys, ts, te, period, hz, p, harsh_hi, c);
        }
        flowing = true;
        prev_hz = hz;
        free = ts;
        if next_melisma {
            continue;
        }
        // the end of the syllable: coda, then a cut between words or a breath at a phrase end
        let breath = breath || owner.phrase_end;
        // a cackle cuts every syllable from the next, a word end deeper
        let gap = if breath {
            js_min(0.08, dur * 0.25)
        } else if owner.word_end {
            js_min(0.05, dur * 0.2) * js_max(o.staccato, c)
        } else {
            js_min(0.035, dur * 0.15) * c
        };
        // the next syllable's onset consonants come before its beat, so this note leaves them room
        // (at most 0.35 of it, 0.2 s): without it a word's first consonant, squeezed between this
        // note's end and the next beat, was only a click
        // (and at least 0.3 of the note stays vowel, so a short note's coda still seals)
        let (coda, len) = cluster(&owner.coda, js_max(0.0, dur * 0.4));
        let next_on = match notes.get(i + 1) {
            Some(m) if m.midi > 0.0 && !melisma(&m.syl) => cluster(&m.syl.onset, js_max(0.0, js_min(js_min(0.2, dur * 0.35), dur * 0.7 - gap - len))).1,
            _ => 0.0,
        };
        let mut ve = te - next_on - gap - len;
        // a cackle doesn't hold a phrase's last note: its "KAAAK" lasts at most 0.6 s, and the
        // rest of the note is silence
        let cut = if breath { c * js_max(0.0, ve - ts - 0.6) } else { 0.0 };
        ve -= cut;
        // a long note at a phrase's end swells into a "KAAAK": up, louder and harsher, then falls;
        // any other long vowel is broken into clucks
        let kaak = breath && c > 0.0 && ve - ts > 0.35;
        if kaak {
            let top = ts + 0.35 * (ve - ts);
            keys.push(CallKey::new(top, &[("pitch", hz * (1.0 + 0.1 * c)), ("pressure", p * (1.2 + 0.6 * c)), ("harsh", harsh_hi)]).curve(Curve::Exp));
        } else {
            clucks(&mut keys, ts, ve, period, hz, p, harsh_hi, c);
        }
        // the vowel holds (a diphthong glides in its last third)
        if let Some(g) = glide {
            let at = js_max(ts + 0.05, ve - js_min(0.15, (ve - ts) * 0.4));
            push(&mut keys, at, &main, &[], None);
            push(&mut keys, ve, &g, &[], None);
        } else {
            push(&mut keys, js_max(ts + 0.02, ve - 0.01), &main, &[], None);
        }
        consonants(&mut keys, ve, &coda);
        let end = te - next_on - gap - cut;
        if breath {
            keys.push(CallKey::new(end, &[("gate", 1.0), ("pitch", hz * (1.0 - 0.1 * c)), ("pressure", p)]).curve(Curve::Exp));
            keys.push(CallKey::new(end + 0.035, &[("gate", 0.0), ("pitch", hz * 0.85)]).curve(Curve::Exp));
            flowing = false;
        } else if gap > 0.0 {
            let dip = if owner.word_end { js_max(o.staccato, c) } else { c };
            keys.push(CallKey::new(end, &[("gate", 1.0)]));
            keys.push(CallKey::new(end + gap * 0.6, &[("gate", 1.0 - 0.8 * dip)]));
        }
        // after the last consonant, back to a neutral shape for the next onset to move from
        if !coda.is_empty() {
            push(&mut keys, end + js_min(0.02, gap), &SCHWA, &[], None);
        }
        free = if flowing { end + gap * 0.6 } else { end + 0.035 };
        if !coda.is_empty() {
            // the next onset starts after the neutral shape above, never under it
            free = js_max(free, end + js_min(0.02, gap));
        }
    }
    if flowing {
        keys.push(CallKey::new(t, &[("gate", 1.0)]));
        keys.push(CallKey::new(t + 0.04, &[("gate", 0.0)]));
    }
    keys.push(CallKey::new(t + 0.1, &[("gate", 0.0)]));
    keys
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(ipa: &str) -> Segment {
        Segment { ipa: ipa.into(), ..Default::default() }
    }

    fn syl(onset: &[&str], v: &str, coda: &[&str], word_end: bool, phrase_end: bool) -> Syllable {
        Syllable { text: v.into(), onset: onset.iter().map(|s| seg(s)).collect(), nucleus: seg(v), coda: coda.iter().map(|s| seg(s)).collect(), word_end, phrase_end, ..Default::default() }
    }

    #[test]
    fn buk_closes_the_beak_then_the_back_of_the_mouth() {
        let notes = vec![SungNote { midi: 60.0, beats: 1.0, syl: syl(&["b"], "ʌ", &["k"], true, true) }];
        let keys = sing_keys(&notes, &ChickenSingOptions::default());
        let at = |name: &str, x: f64| keys.iter().any(|k| k.v.0.iter().any(|(n, v)| *n == name && (*v - x).abs() < 1e-9));
        assert!(at("gape", 0.0), "b closes the beak");
        assert!(at("height", 1.0) && at("tongue", 0.55), "k seals the back of the mouth");
        assert!(at("voice", 0.0), "k is voiceless");
        // the score is in time order once sorted, starts silent and ends silent
        let last = keys.iter().max_by(|a, b| a.t.total_cmp(&b.t)).unwrap();
        assert_eq!(last.v.0, vec![("gate", 0.0)]);
    }

    #[test]
    fn vowels_set_the_tongue_and_the_beak() {
        let (ee, _) = vowel(&seg("i"));
        let (ah, _) = vowel(&seg("ɑ"));
        let (oo, _) = vowel(&seg("u"));
        assert!(ee.tongue > oo.tongue && oo.tongue > ah.tongue, "ee front, oo back, ah in the throat");
        assert!(oo.gape < ee.gape && ee.gape < ah.gape);
        let (a, g) = vowel(&seg("aɪ"));
        assert_eq!(a, vowel_char('a').unwrap());
        assert_eq!(g, vowel_char('ɪ'));
    }

    #[test]
    fn a_words_first_consonant_mid_phrase_gets_its_time() {
        // "see saw": the s of "saw" used to be squeezed to nothing between the end of "see" and
        // the next beat (a click); it now takes its time from the end of "see"
        let notes = vec![
            SungNote { midi: 64.0, beats: 1.0, syl: syl(&["s"], "i", &[], true, false) },
            SungNote { midi: 64.0, beats: 1.0, syl: syl(&["s"], "ɔ", &[], true, true) },
        ];
        let o = ChickenSingOptions { bpm: 90.0, ..Default::default() };
        let keys = sing_keys(&notes, &o);
        let beat2 = o.t0 + 60.0 / 90.0;
        let hiss: Vec<f64> = keys.iter().filter(|k| k.t > o.t0 + 0.1 && k.t < beat2 && k.v.0.contains(&("height", 0.95))).map(|k| k.t).collect();
        let held = hiss.iter().cloned().fold(f64::MIN, f64::max) - hiss.iter().cloned().fold(f64::MAX, f64::min);
        assert!(held > 0.06, "the s of saw is held {held} s");
    }

    #[test]
    fn a_cackled_vowel_is_broken_into_clucks() {
        // one long "ah" inside a phrase: cackling, the larynx snaps shut between clucks; sung, it
        // never closes
        let notes = vec![
            SungNote { midi: 64.0, beats: 2.0, syl: syl(&[], "ɑ", &[], true, false) },
            SungNote { midi: 64.0, beats: 1.0, syl: syl(&["b"], "ɑ", &[], true, true) },
        ];
        let closes = |cackle: f64| {
            let keys = sing_keys(&notes, &ChickenSingOptions { bpm: 90.0, cackle, ..Default::default() });
            keys.iter().filter(|k| k.v.0.contains(&("larynx", 0.0))).count()
        };
        assert_eq!(closes(0.0), 0);
        // 1.33 s at clucks 0.2 s apart: six closures, each held by two keys
        assert!(closes(1.0) >= 8, "{} larynx-closed keys", closes(1.0));
    }
}
