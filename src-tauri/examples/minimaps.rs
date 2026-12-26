//! Makes `data/minimaps.gray`: every look of the ARAM map as a grey picture of 64 x 64, one below the other, for `hud::find_map`.
//! Needed again only when Riot adds a look. Put the 512 x 512 minimaps from CommunityDragon in a folder under the names below
//! (`game/levels/…/2dlevelminimap*.png`), and run it from `src-tauri`: `cargo run --example minimaps -- <folder>`.
#[cfg(windows)]
fn main() {
    let folder = std::env::args().nth(1).expect("the folder with the pictures");
    let mut out = vec![];
    // The order matters: `BLOOM` in `hud.rs` is the third.
    for name in ["2dlevelminimap", "2dlevelminimap_bilgewater2", "2dlevelminimap_bloom", "2dlevelminimap_crepe", "jademinimap"] {
        let s = peel_lib::vision::decode(&std::fs::read(format!("{folder}/{name}.png")).expect(name)).expect(name);
        let n = s.w / 64;
        for y in 0..64 { for x in 0..64 {
            let sum: usize = (0..n * n).map(|i| { let p = ((y * n + i / n) * s.w + x * n + i % n) * 4; s.px[p..p + 3].iter().map(|v| *v as usize).sum::<usize>() }).sum();
            out.push((sum as f64 / (3 * n * n) as f64).round() as u8);
        } }
    }
    std::fs::write("data/minimaps.gray", &out).unwrap();
    println!("{} looks", out.len() / 64 / 64);
}
#[cfg(not(windows))]
fn main() {}
