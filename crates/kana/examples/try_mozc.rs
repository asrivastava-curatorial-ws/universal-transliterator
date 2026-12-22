//! Compiles Mozc's dictionary from a folder and converts sample sentences:
//! cargo run --release -p ut-kana --example try_mozc -- <folder with mozc-*.txt> [romaji...]
use std::time::Instant;
fn main() {
    let mut args = std::env::args().skip(1);
    let folder = args.next().expect("folder");
    let read = |name: &str| std::fs::read_to_string(format!("{folder}/{name}")).expect(name);
    let started = Instant::now();
    let dicts: Vec<String> = (0..10)
        .map(|i| read(&format!("mozc-dictionary{i:02}.txt")))
        .collect();
    let refs: Vec<&str> = dicts.iter().map(String::as_str).collect();
    let bytes = ut_kana::compile(
        &refs,
        &read("mozc-connection_single_column.txt"),
        &read("mozc-id.def"),
    )
    .unwrap();
    eprintln!(
        "compiled {} MB in {:?}",
        bytes.len() / 1_000_000,
        started.elapsed()
    );
    let started = Instant::now();
    let d = ut_kana::Dictionary::from_bytes(bytes).unwrap();
    eprintln!("loaded {} readings in {:?}", d.len(), started.elapsed());
    let samples: Vec<String> = args.collect();
    let default = [
        "watashihagakuseidesu",
        "takusan'nohitogakimasu",
        "konnichiha",
        "kyouhaiitenkidesune",
        "bangaro-runokagakuhakubutsukandehataraiteimasu",
        "nihongowobenkyoushiteimasu",
        "toukyoueki",
        "kinoushinbunwoyomimashita",
        "sumimasen",
        "arigatougozaimasu",
        "kanojohakireidesu",
        "ashitahaameganfurudeshou",
        "kurumadeikimasu",
        "kaishanikimasu",
        "hashiwowataru",
        "hashidetaberu",
        "kisyanokisyagakisyadekisyasita",
    ];
    let list: Vec<String> = if samples.is_empty() {
        default.iter().map(|s| s.to_string()).collect()
    } else {
        samples
    };
    for romaji in list {
        let kana = ut_kana::romaji_to_hiragana(&romaji);
        let started = Instant::now();
        let out = d.convert(&kana);
        let (_, alts) = d.alternatives(&kana, 3);
        println!(
            "{romaji:45} {kana:28} → {out}   [{:?}] {:?}",
            started.elapsed(),
            alts.iter().take(3).collect::<Vec<_>>()
        );
    }
}
