//! cargo run --release -p ut-pinyin --example try_rime -- <folder> [pinyin...]
use std::time::Instant;
fn main() {
    let mut args = std::env::args().skip(1);
    let folder = args.next().expect("folder");
    let read = |name: &str| std::fs::read_to_string(format!("{folder}/{name}")).expect(name);
    let t = Instant::now();
    let simp = ut_pinyin::compile_simplified(&read("pinyin_simp.dict.yaml")).unwrap();
    let trad =
        ut_pinyin::compile_traditional(&read("luna_pinyin.dict.yaml"), &read("essay.txt")).unwrap();
    eprintln!(
        "compiled: simplified {} KB, traditional {} KB in {:?}",
        simp.len() / 1000,
        trad.len() / 1000,
        t.elapsed()
    );
    let t = Instant::now();
    let s = ut_pinyin::Dictionary::from_bytes(&simp).unwrap();
    let tr = ut_pinyin::Dictionary::from_bytes(&trad).unwrap();
    eprintln!(
        "loaded {} + {} entries in {:?}",
        s.len(),
        tr.len(),
        t.elapsed()
    );
    let given: Vec<String> = args.collect();
    let default = [
        "nihao",
        "nihaoshijie",
        "ni hao, shijie",
        "xian",
        "xi'an",
        "womenzaibangluoerdekexuebowuguangongzuo",
        "jintiantianqihenhao",
        "woxiangqubeijing",
        "zhongguorenmin",
        "dianshi",
        "diannao",
        "shoujihao",
        "womendouhenxihuanchifan",
        "zhegewentihenfuza",
        "nvren",
        "lvse",
        "lve",
        "xianzai",
        "fangan",
        "changcheng",
        "yinhang",
        "zhangsan",
    ];
    let list: Vec<String> = if given.is_empty() {
        default.iter().map(|x| x.to_string()).collect()
    } else {
        given
    };
    for p in list {
        let t = Instant::now();
        let a = s.candidates(&p, 5);
        let b = tr.candidates(&p, 3);
        println!("{p:42} {:?} | {:?} [{:?}]", a, b, t.elapsed());
    }
}
