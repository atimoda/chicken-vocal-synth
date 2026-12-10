//! Formants of the chicken's airway for each sung vowel: the transfer function from the syrinx
//! (the foot of the trachea) to the beak, at each vowel's held shape.
//! `cargo run --release -q -p chimera --example chicken_formants [size]`
use chimera::airway::frequency::{find_peaks, linspace, transfer_function};
use chimera::creatures::chicken_sing::vowel_params;
use chimera::creatures::{CreatureVoice, creature_by_id};

fn main() {
    chimera::creatures::init();
    let size: f64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(0.6);
    let def = creature_by_id("chicken").unwrap();
    let freqs = linspace(100.0, 6000.0, 1200);
    for ipa in ["i", "ɪ", "e", "ɛ", "æ", "ɑ", "ʌ", "ɔ", "o", "ʊ", "u", "ə"] {
        let mut init: Vec<(usize, f64)> = vec![(def.param_index("size").unwrap(), size)];
        for (k, x) in vowel_params(ipa) {
            init.push((def.param_index(k).unwrap(), x));
        }
        let v = CreatureVoice::new(def, 48000.0, &init);
        let trachea = v.sim.tubes().iter().find(|(n, _)| *n == "trachea").unwrap().1;
        let net = v.sim.net().unwrap();
        let h = transfer_function(&net.linear_elements(), trachea.first_node(), &freqs, &[]);
        let peaks: Vec<String> = find_peaks(&freqs, &h.mag, 150.0).iter().filter(|p| p.freq < 5000.0).map(|p| format!("{:.0}({:.0}dB)", p.freq, p.db)).collect();
        println!("{ipa:2} {}", peaks.join(" "));
    }
}
